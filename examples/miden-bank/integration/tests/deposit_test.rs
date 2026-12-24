use integration::{
    bank::{balance_key, bank_package, script_package, BALANCES, INITIALIZED},
    helpers::{
        build_tx_script_from_package, create_testing_account_from_package,
        create_testing_note_from_package, AccountCreationConfig, NoteCreationConfig,
    },
};
use miden_client::{
    account::{component::StorageValueName, StorageMapKey, StorageSlotName},
    asset::{Asset, FungibleAsset, NonFungibleAsset},
    note::NoteAssets,
    transaction::RawOutputNote,
    Word,
};
use miden_protocol::errors::MasmError;
use miden_testing::{assert_transaction_executor_error, Auth, MockChain};

#[tokio::test]
async fn deposit_test() -> anyhow::Result<()> {
    let package = bank_package()?;
    let deposit = script_package("deposit-note", &package)?;
    let init = script_package("init-tx-script", &package)?;
    let bank = create_testing_account_from_package(package, Default::default())?;
    let mut builder = MockChain::builder();
    let sender = builder.add_existing_wallet(Auth::IncrNonce)?;
    let other = builder.add_existing_wallet(Auth::IncrNonce)?;
    let faucet = builder.add_existing_basic_faucet(Auth::IncrNonce, "TEST", 2_000_000, None)?;
    let second = builder.add_existing_basic_faucet(Auth::IncrNonce, "PAY", 10_000, None)?;
    let token = FungibleAsset::new(faucet.id(), 1_000_000)?;
    let coin = FungibleAsset::new(second.id(), 50)?;
    let extra = FungibleAsset::new(faucet.id(), 7)?;

    builder.add_account(bank.clone())?;
    let mut notes = Vec::new();
    for (owner, assets) in [
        (sender.id(), vec![token.into(), coin.into()]),
        (other.id(), vec![extra.into()]),
        (sender.id(), vec![extra.into()]),
    ] {
        let note = create_testing_note_from_package(
            deposit.clone(),
            owner,
            NoteCreationConfig {
                assets: NoteAssets::new(assets)?,
                ..Default::default()
            },
        )?;
        notes.push(note.id());
        builder.add_output_note(RawOutputNote::Full(note));
    }
    let mut chain = builder.build()?;
    let tx = chain
        .build_transaction(bank.id())
        .tx_script(build_tx_script_from_package(&init)?)
        .build()?
        .execute()
        .await?;
    chain.add_pending_executed_transaction(&tx)?;
    chain.prove_next_block()?;
    for note in notes {
        let tx = chain
            .build_transaction(bank.id())
            .authenticated_input_note(note)
            .build()?
            .execute()
            .await?;
        chain.add_pending_executed_transaction(&tx)?;
        chain.prove_next_block()?;
    }

    let updated = chain.committed_account(bank.id())?;
    let balances = StorageSlotName::new(BALANCES)?;
    let balance = |owner, asset| {
        updated
            .storage()
            .get_map_item(&balances, StorageMapKey::new(balance_key(owner, asset)))
    };
    assert_ne!(token.to_id_word()[2], faucet.id().suffix());
    assert_eq!(
        balance(sender.id(), token)?,
        Word::from([1_000_007u32, 0, 0, 0])
    );
    assert_eq!(balance(sender.id(), coin)?, coin.to_value_word());
    assert_eq!(balance(other.id(), token)?, extra.to_value_word());
    assert_eq!(balance(other.id(), coin)?, Word::default());
    assert_eq!(
        u64::from(updated.vault().get_balance(token.id())?),
        1_000_014
    );
    assert_eq!(u64::from(updated.vault().get_balance(coin.id())?), 50);
    Ok(())
}

#[tokio::test]
async fn signed_bank_pays_fees_from_its_reserve() -> anyhow::Result<()> {
    use integration::helpers::account_component_from_package;
    use miden_client::account::component::BasicWallet;
    use miden_standards::{
        account::auth::{commit_fee_conversion_info, FeeConversionInfo},
        note::TxFeeNote,
    };

    let package = bank_package()?;
    let init = script_package("init-tx-script", &package)?;
    let component = account_component_from_package(package.clone(), &Default::default())?;
    let mut builder = MockChain::builder().verification_base_fee(10);
    let bank = builder.add_existing_account_from_components(
        Auth::basic_falcon(),
        [component, BasicWallet.into()],
    )?;
    let owner = builder.add_existing_wallet(Auth::IncrNonce)?.id();

    // As in the clients, the bank receives its own funding before initialization.
    // The depositor uses the same asset, so vault and ledger must diverge by the reserve.
    let reserve = 100_000;
    let funding = builder.add_p2id_note_with_fee(bank.id(), reserve)?;
    let faucet = funding.assets().iter().next().unwrap().id().faucet_id();
    let asset = FungibleAsset::new(faucet, 1_000)?;
    let deposit = create_testing_note_from_package(
        script_package("deposit-note", &package)?,
        owner,
        NoteCreationConfig {
            assets: NoteAssets::new(vec![asset.into()])?,
            ..Default::default()
        },
    )?;
    builder.add_output_note(RawOutputNote::Full(deposit.clone()));
    let mut chain = builder.build()?;
    // Mirror the v0.19 client's default AuthSingleSig arguments on a fee-charging chain.
    let (args, conversion) = commit_fee_conversion_info(
        FeeConversionInfo::one_to_one(chain.fee_faucet_id()),
        Word::empty(),
    );
    let mut fees = 0;
    for note in [Some(funding.id()), None, Some(deposit.id())] {
        let tx = chain
            .build_transaction(bank.id())
            .auth_args(args)
            .add_advice_map_entry(args, conversion.clone());
        let tx = match note {
            Some(id) => tx.authenticated_input_note(id),
            None => tx.tx_script(build_tx_script_from_package(&init)?),
        };
        let tx = tx.build()?.execute().await?;
        assert_eq!(tx.output_notes().num_notes(), 1);
        let fee_note = tx.output_notes().get_note(0);
        assert_eq!(fee_note.metadata().tag(), TxFeeNote::TAG);
        let fee = fee_note.assets().iter().next().unwrap().unwrap_fungible();
        assert_eq!(fee.id(), asset.id());
        assert!(fee.amount().as_u64() > 0);
        fees += fee.amount().as_u64();
        chain.add_pending_executed_transaction(&tx)?;
        chain.prove_next_block()?;
    }

    let bank = chain.committed_account(bank.id())?;
    let key = StorageMapKey::new(balance_key(owner, asset));
    let ledger = bank
        .storage()
        .get_map_item(&StorageSlotName::new(BALANCES)?, key)?;
    assert_eq!(ledger, asset.to_value_word());
    assert!(fees < reserve);
    assert_eq!(
        u64::from(bank.vault().get_balance(asset.id())?),
        reserve + 1_000 - fees
    );
    Ok(())
}

enum Deposit {
    BeforeInit,
    AboveLimit,
    BalanceOverflow,
    Nft,
    Empty,
}

async fn reject(case: Deposit, expected: &'static str) -> anyhow::Result<()> {
    let mut builder = MockChain::builder();
    let sender = builder.add_existing_wallet(Auth::IncrNonce)?;
    let faucet = builder.add_existing_basic_faucet(Auth::IncrNonce, "TEST", 2_000_000, None)?;
    let mut config = AccountCreationConfig::default();
    if !matches!(case, Deposit::BeforeInit) {
        config.init_storage_data.insert_value(
            StorageValueName::from_slot_name(&StorageSlotName::new(INITIALIZED)?),
            Word::from([1u32, 0, 0, 0]),
        )?;
    }
    let one = FungibleAsset::new(faucet.id(), 1)?;
    let assets: Vec<Asset> = match case {
        Deposit::BeforeInit => vec![one.into()],
        Deposit::AboveLimit => vec![FungibleAsset::new(faucet.id(), 1_000_001)?.into()],
        Deposit::BalanceOverflow => {
            // Seed just the ledger so a vault overflow cannot mask a missing ledger check.
            let max = FungibleAsset::new(faucet.id(), u64::from(FungibleAsset::MAX_AMOUNT))?;
            config.init_storage_data.insert_map_entry(
                StorageSlotName::new(BALANCES)?,
                balance_key(sender.id(), one),
                max.to_value_word(),
            )?;
            vec![one.into()]
        }
        Deposit::Nft => {
            let nft = builder.add_existing_non_fungible_faucet(Auth::IncrNonce, "NFT")?;
            vec![NonFungibleAsset::from_parts(nft.id(), Word::from([25u32, 0, 7, 0])).into()]
        }
        Deposit::Empty => vec![],
    };
    let package = bank_package()?;
    let note = create_testing_note_from_package(
        script_package("deposit-note", &package)?,
        sender.id(),
        NoteCreationConfig {
            assets: NoteAssets::new(assets)?,
            ..Default::default()
        },
    )?;
    let bank = create_testing_account_from_package(package, config)?;
    builder.add_account(bank.clone())?;
    builder.add_output_note(RawOutputNote::Full(note.clone()));
    let chain = builder.build()?;
    let result = chain
        .build_transaction(bank.id())
        .authenticated_input_note(note.id())
        .build()?
        .execute()
        .await;
    assert_transaction_executor_error!(result, MasmError::new(expected));
    assert_eq!(chain.committed_account(bank.id())?, &bank);
    Ok(())
}

#[tokio::test]
async fn deposit_without_init_should_fail() -> anyhow::Result<()> {
    reject(Deposit::BeforeInit, "bank not initialized").await
}

#[tokio::test]
async fn deposit_exceeds_max_should_fail() -> anyhow::Result<()> {
    reject(Deposit::AboveLimit, "deposit limit exceeded").await
}

#[tokio::test]
async fn deposit_nft_with_zero_padding_should_fail() -> anyhow::Result<()> {
    reject(
        Deposit::Nft,
        "fungible asset ID's composition must be fungible",
    )
    .await
}

#[tokio::test]
async fn balance_overflow_should_fail() -> anyhow::Result<()> {
    reject(Deposit::BalanceOverflow, "balance limit exceeded").await
}

#[tokio::test]
async fn empty_deposit_should_fail() -> anyhow::Result<()> {
    reject(Deposit::Empty, "deposit needs assets").await
}

#[tokio::test]
async fn deposit_checks_the_sender_in_the_account() -> anyhow::Result<()> {
    use miden_standards::testing::note::NoteBuilder;
    let mut builder = MockChain::builder();
    let sender = builder.add_existing_wallet(Auth::IncrNonce)?;
    let faucet = builder.add_existing_basic_faucet(Auth::IncrNonce, "TEST", 100, None)?;
    let package = bank_package()?;
    let mut config = AccountCreationConfig::default();
    config.init_storage_data.insert_value(
        StorageValueName::from_slot_name(&StorageSlotName::new(INITIALIZED)?),
        Word::from([1u32, 0, 0, 0]),
    )?;
    let bank = create_testing_account_from_package(package.clone(), config)?;
    let note = NoteBuilder::new(sender.id(), rand::rng())
        .add_assets([FungibleAsset::new(faucet.id(), 10)?.into()])
        .code(
            r#"
            use bank_account
            use miden::protocol::active_note
            @note_script
            pub proc main()
                push.0 exec.active_note::get_asset
                exec.active_note::get_sender add.1
                call.bank_account::deposit
                dropw dropw drop drop
            end
        "#,
        )
        .dynamically_linked_packages([(*package).clone()])
        .build()?;
    builder.add_account(bank.clone())?;
    builder.add_output_note(RawOutputNote::Full(note.clone()));
    let chain = builder.build()?;
    let result = chain
        .build_transaction(bank.id())
        .authenticated_input_note(note.id())
        .build()?
        .execute()
        .await;
    assert_transaction_executor_error!(result, MasmError::new("wrong depositor"));
    Ok(())
}

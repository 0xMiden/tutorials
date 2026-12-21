use integration::{
    bank::{balance_key, bank_package, script_package, withdrawal_storage, BALANCES},
    helpers::{
        build_tx_script_from_package, create_testing_account_from_package,
        create_testing_note_from_package, NoteCreationConfig,
    },
};
use miden_client::{
    account::{AccountId, StorageMapKey, StorageSlotName},
    asset::FungibleAsset,
    auth::AuthScheme,
    note::{Note, NoteAssets, NoteTag, NoteType, P2idNoteStorage, PartialNoteMetadata},
    transaction::RawOutputNote,
    Felt, Word,
};
use miden_protocol::{assembly::Package, errors::MasmError};
use miden_testing::{assert_transaction_executor_error, Auth, MockChain};
use std::sync::Arc;

struct FundedBank {
    chain: MockChain,
    bank: AccountId,
    depositor: AccountId,
    stranger: AccountId,
    faucet: AccountId,
    package: Arc<Package>,
    request: Arc<Package>,
    valid_request: Note,
}

impl FundedBank {
    async fn new(visibility: NoteType, serial: Word, amount: u64) -> anyhow::Result<Self> {
        let package = bank_package()?;
        let init = script_package("init-tx-script", &package)?;
        let deposit = script_package("deposit-note", &package)?;
        let request = script_package("withdraw-request-note", &package)?;
        let account = create_testing_account_from_package(package.clone(), Default::default())?;
        let bank = account.id();
        let mut builder = MockChain::builder();
        builder.add_account(account)?;
        let faucet = builder
            .add_existing_basic_faucet(Auth::IncrNonce, "TEST", 10_000, None)?
            .id();
        let depositor = builder
            .add_existing_wallet(Auth::BasicAuth {
                auth_scheme: AuthScheme::Falcon512Poseidon2,
            })?
            .id();
        let stranger = builder.add_existing_wallet(Auth::IncrNonce)?.id();
        let asset = FungibleAsset::new(faucet, 1_000)?;
        let note = create_testing_note_from_package(
            deposit,
            depositor,
            NoteCreationConfig {
                assets: NoteAssets::new(vec![asset.into()])?,
                ..Default::default()
            },
        )?;
        builder.add_output_note(RawOutputNote::Full(note.clone()));
        let storage = withdrawal_storage(
            depositor,
            FungibleAsset::new(faucet, amount)?,
            serial,
            visibility,
        );
        assert_eq!(storage.len(), 14);
        let valid_request = create_testing_note_from_package(
            request.clone(),
            depositor,
            NoteCreationConfig {
                storage,
                ..Default::default()
            },
        )?;
        builder.add_output_note(RawOutputNote::Full(valid_request.clone()));
        let mut chain = builder.build()?;
        let early = chain
            .build_transaction(bank)
            .authenticated_input_note(valid_request.id())
            .build()?
            .execute()
            .await;
        assert_transaction_executor_error!(early, MasmError::new("bank not initialized"));
        let tx = chain
            .build_transaction(bank)
            .tx_script(build_tx_script_from_package(&init)?)
            .build()?
            .execute()
            .await?;
        chain.add_pending_executed_transaction(&tx)?;
        chain.prove_next_block()?;
        let tx = chain
            .build_transaction(bank)
            .authenticated_input_note(note.id())
            .tx_script(check_ledger(&package, depositor, asset, 1_000)?)
            .build()?
            .execute()
            .await?;
        chain.add_pending_executed_transaction(&tx)?;
        chain.prove_next_block()?;
        let fixture = Self {
            chain,
            bank,
            depositor,
            stranger,
            faucet,
            package,
            request,
            valid_request,
        };
        fixture.check_balance(1_000)?;
        Ok(fixture)
    }

    fn check_balance(&self, amount: u64) -> anyhow::Result<()> {
        let account = self.chain.committed_account(self.bank)?;
        let asset = FungibleAsset::new(self.faucet, amount)?;
        let key = StorageMapKey::new(balance_key(self.depositor, asset));
        let balance = account
            .storage()
            .get_map_item(&StorageSlotName::new(BALANCES)?, key)?;
        assert_eq!(balance, asset.to_value_word());
        assert_eq!(u64::from(account.vault().get_balance(asset.id())?), amount);
        Ok(())
    }

    fn request_note(&self, sender: AccountId, storage: Vec<Felt>) -> anyhow::Result<Note> {
        create_testing_note_from_package(
            self.request.clone(),
            sender,
            NoteCreationConfig {
                storage,
                ..Default::default()
            },
        )
    }
}

#[tokio::test]
async fn withdraw_test() -> anyhow::Result<()> {
    for (visibility, amount) in [
        (NoteType::Public, 500),
        (NoteType::Private, 500),
        (NoteType::Private, 1_000),
    ] {
        let remaining = 1_000 - amount;
        // Fixed only for this one synthetic payment per chain.
        let serial = Word::from([11u32, 22, 33, 44]);
        let mut fixture = FundedBank::new(visibility, serial, amount).await?;
        let owner = fixture.depositor;
        let bank = fixture.bank;
        let asset = FungibleAsset::new(fixture.faucet, amount)?;
        let expected = Note::new(
            NoteAssets::new(vec![asset.into()])?,
            PartialNoteMetadata::new(bank, visibility)
                .with_tag(NoteTag::with_account_target(owner)),
            P2idNoteStorage::new(owner).into_recipient(serial),
        );

        let chain = &mut fixture.chain;
        let tx = chain
            .build_transaction(bank)
            .authenticated_input_note(fixture.valid_request.id())
            .tx_script(check_ledger(&fixture.package, owner, asset, remaining)?)
            .expected_output_notes(vec![RawOutputNote::Full(expected.clone())])
            .build()?
            .execute()
            .await?;
        assert_eq!(tx.output_notes().num_notes(), 1);
        assert_eq!(tx.output_notes().get_note(0).header(), expected.header());
        chain.add_pending_executed_transaction(&tx)?;
        chain.prove_next_block()?;
        fixture.check_balance(remaining)?;

        let chain = &mut fixture.chain;
        let consume = |account| {
            let tx = chain.build_transaction(account);
            if visibility == NoteType::Public {
                tx.authenticated_input_note(expected.id())
            } else {
                // A private output needs out-of-band delivery of its full details.
                tx.unauthenticated_input_note(expected.clone())
            }
        };
        let wrong = consume(fixture.stranger).build()?.execute().await;
        assert_transaction_executor_error!(
            wrong,
            MasmError::new("the active account is not the target account the note commits to")
        );
        let receive = consume(owner).build()?.execute().await?;
        chain.add_pending_executed_transaction(&receive)?;
        chain.prove_next_block()?;
        let wallet = chain.committed_account(owner)?;
        assert_eq!(u64::from(wallet.vault().get_balance(asset.id())?), amount);
        println!("{visibility:?} P2ID consumed, bank {remaining}, depositor {amount}");
    }
    Ok(())
}

#[tokio::test]
async fn invalid_withdrawals() -> anyhow::Result<()> {
    let serial = Word::from([1u32, 2, 3, 4]);
    let fixture = FundedBank::new(NoteType::Public, serial, 500).await?;
    let owner = fixture.depositor;
    let asset = FungibleAsset::new(fixture.faucet, 500)?;
    let valid = withdrawal_storage(owner, asset, serial, NoteType::Public);
    let attached = create_testing_note_from_package(
        fixture.request.clone(),
        owner,
        NoteCreationConfig {
            storage: valid.clone(),
            assets: NoteAssets::new(vec![asset.into()])?,
            ..Default::default()
        },
    )?;
    let result = fixture
        .chain
        .build_transaction(fixture.bank)
        .unauthenticated_input_note(attached)
        .build()?
        .execute()
        .await;
    assert_transaction_executor_error!(result, MasmError::new("request must carry no assets"));
    fixture.check_balance(1_000)?;

    let mut cases = vec![
        (owner, valid[..4].to_vec(), "expected 14 request items"),
        (owner, valid[..13].to_vec(), "expected 14 request items"),
        (
            fixture.stranger,
            withdrawal_storage(fixture.stranger, asset, serial, NoteType::Public),
            "insufficient balance",
        ),
    ];
    let mut long = valid.clone();
    long.push(Felt::ZERO);
    cases.push((
        owner,
        long,
        "the number of note storage items exceeds the maximum accepted by the note script",
    ));
    for (index, replacement, message) in [
        (0, Felt::ZERO, "empty withdrawal"),
        (0, Felt::from(1_001u32), "insufficient balance"),
        (0, Felt::from(FungibleAsset::MAX_AMOUNT) + Felt::ONE,
            "fungible asset build operation called with amount that exceeds the maximum allowed asset amount"),
        (1, Felt::ONE, "nonzero asset padding"),
        (
            2,
            fixture.faucet.suffix(),
            "fungible asset ID's composition must be fungible",
        ),
        (8, valid[8] + Felt::ONE, "wrong payment tag"),
        (9, Felt::from(2u32), "invalid payment type"),
        (10, valid[10] + Felt::ONE, "wrong P2ID script root"),
        (13, valid[13] + Felt::ONE, "wrong P2ID script root"),
    ] {
        let mut bad = valid.clone();
        bad[index] = replacement;
        cases.push((owner, bad, message));
    }
    for (sender, storage, message) in cases {
        let request = fixture.request_note(sender, storage)?;
        let result = fixture
            .chain
            .build_transaction(fixture.bank)
            .unauthenticated_input_note(request)
            .build()?
            .execute()
            .await;
        assert_transaction_executor_error!(result, MasmError::new(message));
        fixture.check_balance(1_000)?;
    }
    Ok(())
}

fn check_ledger(
    package: &Package,
    owner: AccountId,
    asset: FungibleAsset,
    expected: u64,
) -> anyhow::Result<miden_client::transaction::TransactionScript> {
    use miden_standards::code_builder::CodeBuilder;

    let id = asset.to_id_word();
    let code = format!(
        r#"
        use bank_account
        @transaction_script
        pub proc main()
            push.0.0.0.0
            push.{}.{}.0.0
            push.{}.{}
            call.bank_account::get_depositor_balance
            eq.{expected} assert.err="unexpected ledger balance"
            dropw dropw drop
        end
        "#,
        id[3],
        id[2],
        owner.prefix().as_felt(),
        owner.suffix(),
    );
    Ok(CodeBuilder::new()
        .with_warnings_as_errors(true)
        .with_dynamically_linked_package(package)?
        .compile_tx_script(code)?)
}

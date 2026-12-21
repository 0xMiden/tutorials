use integration::{
    bank::{bank_package, script_package, INITIALIZED},
    helpers::{build_tx_script_from_package, create_testing_account_from_package},
};
use miden_client::{account::StorageSlotName, Word};
use miden_protocol::errors::MasmError;
use miden_testing::{assert_transaction_executor_error, MockChain};

#[tokio::test]
async fn init_test() -> anyhow::Result<()> {
    let package = bank_package()?;
    let init = script_package("init-tx-script", &package)?;
    let script = build_tx_script_from_package(&init)?;
    let bank = create_testing_account_from_package(package, Default::default())?;
    let flag = StorageSlotName::new(INITIALIZED)?;
    assert_eq!(bank.storage().get_item(&flag)?, Word::default());

    let mut builder = MockChain::builder();
    builder.add_account(bank.clone())?;
    let mut chain = builder.build()?;
    let tx = chain
        .build_transaction(bank.id())
        .tx_script(script.clone())
        .build()?
        .execute()
        .await?;
    chain.add_pending_executed_transaction(&tx)?;
    chain.prove_next_block()?;
    let updated = chain.committed_account(bank.id())?;
    assert_eq!(
        updated.storage().get_item(&flag)?,
        Word::from([1u32, 0, 0, 0])
    );

    let repeat = chain
        .build_transaction(bank.id())
        .tx_script(script)
        .build()?
        .execute()
        .await;
    assert_transaction_executor_error!(repeat, MasmError::new("bank already initialized"));
    Ok(())
}

#[tokio::test]
async fn signed_bank_requires_owner() -> anyhow::Result<()> {
    use integration::helpers::account_component_from_package;
    use miden_client::{account::component::BasicWallet, auth::AuthScheme};
    use miden_testing::Auth;

    let package = bank_package()?;
    let init = script_package("init-tx-script", &package)?;
    let script = build_tx_script_from_package(&init)?;
    let component = account_component_from_package(package, &Default::default())?;
    let mut builder = MockChain::builder();
    let bank = builder.add_existing_account_from_components(
        Auth::BasicAuth {
            auth_scheme: AuthScheme::Falcon512Poseidon2,
        },
        [component, BasicWallet.into()],
    )?;
    let signed = builder.build()?;
    signed
        .build_transaction(bank.id())
        .tx_script(script.clone())
        .build()?
        .execute()
        .await?;

    // Add the identical account to a second chain without registering its signer.
    let mut builder = MockChain::builder();
    builder.add_account(bank.clone())?;
    let unsigned = builder.build()?;
    let error = unsigned
        .build_transaction(bank.id())
        .tx_script(script)
        .build()?
        .execute()
        .await
        .expect_err("missing owner key");
    assert!(
        matches!(
            error,
            miden_tx::TransactionExecutorError::MissingAuthenticator
        ),
        "{error:?}"
    );
    Ok(())
}

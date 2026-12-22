---
sidebar_position: 6
title: "Part 6: Transaction Scripts"
description: "Initialize the bank through a transaction script, reject a second initialization and test owner authentication."
---

# Part 6: Transaction Scripts

Until now the deposit fixture has opened the bank by seeding its storage. A newly created bank starts closed. In this part you'll send an initialization transaction, commit it, then retry the deposit that the closed bank refused.

## Transaction scripts and note scripts

|                    | Note script                  | Transaction script      |
| ------------------ | ---------------------------- | ----------------------- |
| Selected by        | The note's recipient         | The transaction builder |
| Runs               | During input note processing | After the input notes   |
| Active note sender | Available                    | No active note          |
| Bank example       | Pass each asset to `deposit` | Call `initialize`       |

A transaction script cannot open the bank in time for a deposit earlier in **the same transaction**. Commit initialization first. Both script types can call public account procedures. A separate account authentication procedure determines which transactions may succeed.

## Step 1. Assemble the initialization script

```bash
mkdir -p contracts/init-tx-script
```

```toml title="contracts/init-tx-script/miden-project.toml"
[package]
name = "init-tx-script"
version = "0.1.0"

[lib]
path = "init_tx_script.masm"
kind = "tx-script"
namespace = "init_tx_script"

[dependencies]
bank-account = { path = "../bank-account", version = "0.1.0", linkage = "dynamic" }
```

```masm title="contracts/init-tx-script/init_tx_script.masm"
use bank_account

@transaction_script
pub proc main()
    call.bank_account::initialize
end
```

The call takes no arguments and returns a padded frame. Its procedure root is resolved from the bank package supplied to `script_package`. `TransactionScript::from_package` selects the `@transaction_script` export.

## Step 2. Verify the transition and authorization

Create the following test file. The first test compares complete words before and after the committed transaction. The second test uses two independent synthetic chains. Only one registers the signing key for the same account.

```rust title="integration/tests/init_test.rs"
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
```

`NoAuth` makes the first test possible without a signer. In the second, `Auth::BasicAuth` supplies a Falcon512Poseidon2 signer. Adding just the account to a fresh chain omits that signer and yields `MissingAuthenticator`. The guard inside `initialize` prevents a second call. The guard does not identify an owner.

## Step 3. Remove the seeded flag

Replace `integration/tests/credit.rs`. The default configuration uses the zero word from Part 1. The first attempted deposit fails, leaving the input available. The next transaction opens the bank. The oversized deposit still fails, then the original note succeeds.

```rust title="integration/tests/credit.rs"
mod support;

use integration::{
    bank::{balance_key, bank_package, script_package, BALANCES, INITIALIZED},
    helpers::{build_tx_script_from_package, create_testing_account_from_package},
};
use miden_client::{
    account::{StorageMapKey, StorageSlotName},
    asset::FungibleAsset,
    transaction::RawOutputNote,
    Word,
};
use miden_protocol::errors::MasmError;
use miden_testing::{assert_transaction_executor_error, Auth, MockChain};

#[tokio::test]
async fn credit() -> anyhow::Result<()> {
    let package = bank_package()?;
    let init = script_package("init-tx-script", &package)?;
    let bank = create_testing_account_from_package(package.clone(), Default::default())?;
    let mut builder = MockChain::builder();
    builder.add_account(bank.clone())?;
    let sender = builder.add_existing_wallet(Auth::IncrNonce)?.id();
    let faucet = builder.add_existing_basic_faucet(Auth::IncrNonce, "TEST", 2_000_000, None)?.id();
    let asset = FungibleAsset::new(faucet, 1_000)?;
    let large = FungibleAsset::new(faucet, 1_000_001)?;
    let note = support::deposit_note(&package, sender, asset)?;
    let bad = support::deposit_note(&package, sender, large)?;
    builder.add_output_note(RawOutputNote::Full(note.clone()));
    builder.add_output_note(RawOutputNote::Full(bad.clone()));
    let mut chain = builder.build()?;

    let closed = chain.build_transaction(bank.id())
        .authenticated_input_note(note.id()).build()?.execute().await;
    assert_transaction_executor_error!(closed, MasmError::new("bank not initialized"));

    let init_tx = chain.build_transaction(bank.id())
        .tx_script(build_tx_script_from_package(&init)?).build()?.execute().await?;
    chain.add_pending_executed_transaction(&init_tx)?;
    chain.prove_next_block()?;
    let flag = StorageSlotName::new(INITIALIZED)?;
    assert_eq!(chain.committed_account(bank.id())?.storage().get_item(&flag)?,
        Word::from([1u32, 0, 0, 0]));

    let result = chain.build_transaction(bank.id())
        .authenticated_input_note(bad.id()).build()?.execute().await;
    assert_transaction_executor_error!(result, MasmError::new("deposit limit exceeded"));

    let tx = chain.build_transaction(bank.id())
        .authenticated_input_note(note.id()).build()?.execute().await?;
    chain.add_pending_executed_transaction(&tx)?;
    chain.prove_next_block()?;
    let updated = chain.committed_account(bank.id())?;
    let key = StorageMapKey::new(balance_key(sender, asset));
    let balance = updated.storage().get_map_item(&StorageSlotName::new(BALANCES)?, key)?;
    assert_eq!(balance, Word::from([1_000u32, 0, 0, 0]));
    assert_eq!(u64::from(updated.vault().get_balance(asset.id())?), 1_000);
    println!("ledger 1000, vault 1000");
    Ok(())
}
```

```bash
cargo test --locked -p integration --tests
```

You should see **7 passing tests** across the integration test files. The new tests are `init_test` and `signed_bank_requires_owner`. The existing `credit` test now also checks the closed bank. If the good deposit still fails, verify that you committed the initialization block and started the next transaction by account ID.

:::warning Owner keys and fees
The companion network client builds the bank with `AuthSingleSig` and `BasicWallet`. A wallet can move vault assets. Never deploy the permissive `NoAuth` test fixture. A signed client must retain its owner key, sync and wait for each transaction to commit. A fee-paying chain requires native tokens in the bank as well as funds in the depositor's wallet. All tests here stay on MockChain.
:::

## Next Steps

Continue to [Part 7: Creating Output Notes](./07-output-notes.md).

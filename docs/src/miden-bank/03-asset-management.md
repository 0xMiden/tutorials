---
sidebar_position: 3
title: "Part 3: Asset Management"
description: "Validate fungible assets, credit a depositor and commit a vault update on MockChain."
---

# Part 3: Asset Management

A successful deposit changes two records in one transaction. Suppose Alice and Bob each deposit 1,000 units from the same faucet. The vault holds 2,000 units, while each ledger key reads 1,000. A failure during either change prevents the whole transaction from committing.

## Step 1. Understand the asset on the stack

A fungible asset occupies eight field elements. Here is the layout from the top of the stack down.

| Word    | Elements                                       |
| ------- | ---------------------------------------------- |
| `ID`    | `[0, 0, encoded_faucet_suffix, faucet_prefix]` |
| `VALUE` | `[amount, 0, 0, 0]`                            |

The low byte of `ID[2]` includes the version and composition. Even an NFT can have zeros in some value positions. Use the standard fungible validator to check composition, asset class and value shape. The kernel also enforces its asset rules when the vault changes.

## Step 2. Turn the preview into a deposit

Remove the temporary comment and `preview_credit` procedure at the end of `bank_account.masm`, including its attribute. Keep `credit` and `MAX_DEPOSIT`. Add the following imports at the top.

```masm title="contracts/bank-account/bank_account.masm"
use miden::protocol::active_note
use miden::standards::assets::fungible_asset
```

Append these procedures. The interface still has three exports. `deposit` takes the place of `preview_credit`.

```masm title="contracts/bank-account/bank_account.masm"
proc require_initialized()
    push.FLAG[0..2] exec.active_account::get_item
    assert.err="bank not initialized" drop drop drop
end

# [suffix, prefix, ID, VALUE] -> [BALANCE, KEY, ID, VALUE]
proc load_entry()
    exec.balance_key
    dupw push.BALANCES[0..2] exec.active_account::get_map_item
end

# [BALANCE, KEY, ID, VALUE] -> [ID, VALUE]
proc save_entry()
    swapw push.BALANCES[0..2] exec.native_account::set_map_item dropw
end

@account_procedure
pub proc deposit(depositor: AccountId, asset: Asset)
    exec.require_initialized
    # Check both supplied limbs against the active note, even for custom scripts.
    exec.active_note::get_sender
    movup.2 assert_eq.err="wrong depositor" assert_eq.err="wrong depositor"
    exec.fungible_asset::validate

    exec.active_note::get_sender exec.load_entry
    # [current, 0, 0, 0, KEY, ID, amount, 0, 0, 0, ...]
    dup.12 exec.credit exec.save_entry
    exec.native_account::add_asset dropw
    exec.sys::truncate_stack
end
```

The note supplies an account ID. The bank reads the sender from the active note again and compares **both limbs** before crediting anyone. Even a caller with a different note script must satisfy the comparison. Calling `deposit` outside a note cannot supply this context.

Trace the successful path after `load_entry`.

| Stack depths | Contents                                 |
| ------------ | ---------------------------------------- |
| 0–3          | Current balance word                     |
| 4–7          | Copy of the map key retained for writing |
| 8–11         | Asset ID                                 |
| 12–15        | Asset value, with the amount at depth 12 |

`dup.12` copies the amount. `credit` replaces the current balance with the sum. `save_entry` places the key above the new balance, writes it and drops the old value. The original asset is still on the stack for `native_account::add_asset`. That operation returns the vault's new asset value, which the procedure discards.

## Step 3. Supply one asset in a test note

The bank reads a real note sender, so a plain transaction script cannot simulate the deposit. Use a short inline note for this test. It checks the number of assets **before** writing into an eight-element local buffer. Part 4 will replace this single-asset driver with a separate package.

```bash
mkdir -p integration/tests/support
```

```rust title="integration/tests/support/mod.rs"
use miden_client::{account::AccountId, asset::FungibleAsset, note::Note};
use miden_protocol::assembly::Package;
use miden_standards::testing::note::NoteBuilder;
use std::sync::Arc;

pub fn deposit_note(
    package: &Arc<Package>, sender: AccountId, asset: FungibleAsset,
) -> anyhow::Result<Note> {
    Ok(NoteBuilder::new(sender, rand::rng())
        .add_assets([asset.into()])
        .dynamically_linked_packages([(**package).clone()])
        .code(r#"
            use bank_account
            use miden::protocol::active_note
            use miden::protocol::asset
            @note_script
            @locals(8)
            pub proc main()
                exec.active_note::get_initial_num_assets eq.1 assert
                locaddr.0 exec.active_note::remove_all_assets drop
                locaddr.0 exec.asset::load
                exec.active_note::get_sender
                call.bank_account::deposit
                dropw dropw drop drop
            end
        "#)
        .build()?)
}
```

## Step 4. Check the ledger and vault

Replace `integration/tests/credit.rs`. The previous test called the temporary preview. This version reaches the same limit through the real deposit. Until we have an initialization script, seed the flag to one in this test fixture. Keep the guard in the account.

```rust title="integration/tests/credit.rs"
mod support;

use integration::{
    bank::{balance_key, bank_package, BALANCES, INITIALIZED},
    helpers::{create_testing_account_from_package, AccountCreationConfig},
};
use miden_client::{
    account::{component::StorageValueName, StorageMapKey, StorageSlotName},
    asset::FungibleAsset,
    transaction::RawOutputNote,
    Word,
};
use miden_protocol::errors::MasmError;
use miden_testing::{assert_transaction_executor_error, Auth, MockChain};

#[tokio::test]
async fn credit() -> anyhow::Result<()> {
    let package = bank_package()?;
    let mut config = AccountCreationConfig::default();
    config.init_storage_data.insert_value(
        StorageValueName::from_slot_name(&StorageSlotName::new(INITIALIZED)?),
        Word::from([1u32, 0, 0, 0]),
    )?;
    let bank = create_testing_account_from_package(package.clone(), config)?;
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
cargo test --locked -p integration --tests -- --nocapture
```

You should see **2 passing tests** across the integration test files. The `credit` test prints the following line.

```text
ledger 1000, vault 1000
```

`execute` returns the proposed changes. Add the result to the pending block and call `prove_next_block` before looking up the committed account. The original `bank` value still represents the starting state.

## Where withdrawal fits

A withdrawal will use the same key and the same two storage helpers. It must compare the requested amount with the current balance before subtracting. It also needs a destination for the removed asset. We'll add that export together with its P2ID payment in Part 7, so this component never exposes a partially implemented withdrawal.

## Next Steps

Continue to [Part 4: Note Scripts](./04-note-scripts.md).

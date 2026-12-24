---
sidebar_position: 1
title: "Part 1: Account Components and Storage"
description: "Define an account procedure, initialize a value slot and read a map keyed by depositor and asset."
---

# Part 1: Account Components and Storage

The bank holds assets in a **vault**. Its **ledger** records how much of each asset belongs to each depositor. Two deposits from different people can increase the same vault balance while changing different map entries.

## Step 1. Name the slots

| Slot                              | Kind  | Initial state                                |
| --------------------------------- | ----- | -------------------------------------------- |
| `bank_account::bank::initialized` | Value | `[0, 0, 0, 0]`                               |
| `bank_account::bank::balances`    | Map   | Empty, so an absent key reads as a zero word |

A word contains four field elements. In the stack comments below the **leftmost element is on top**. A sequence of pushes places the last value on top. For example, `push.0.0.0.1` leaves `[1, 0, 0, 0]`.

Replace the entire contents of `bank_account.masm`. The first exported procedure sets the flag. The second reads an entry without moving assets.

```masm title="contracts/bank-account/bank_account.masm"
use miden::core::sys
use miden::protocol::active_account
use miden::protocol::native_account
use {AccountId, Asset} from miden::protocol::types

const FLAG = word("bank_account::bank::initialized")
const BALANCES = word("bank_account::bank::balances")

@account_procedure
pub proc initialize()
    push.FLAG[0..2] exec.active_account::get_item
    assertz.err="bank already initialized" drop drop drop

    push.0.0.0.1 push.FLAG[0..2] exec.native_account::set_item dropw
end

# [suffix, prefix, ID, VALUE] -> [KEY, ID, VALUE]
# ID[2] includes the metadata byte. Copy it intact before moving the two account limbs.
proc balance_key()
    dup.4 dup.6
    # [id3, id2, suffix, prefix, ID, VALUE]
    movup.2 movup.3
    # [prefix, suffix, id3, id2, ID, VALUE]
end

@account_procedure
pub proc get_depositor_balance(depositor: AccountId, asset: Asset) -> felt
    exec.balance_key
    push.BALANCES[0..2] exec.active_account::get_map_item
    # [amount, 0, 0, 0, ID, VALUE, pad(6)]
    movdn.11 dropw dropw drop drop drop
    exec.sys::truncate_stack
end
```

`word("…")` derives a constant from a slot name. The account APIs take the two limbs selected by `[0..2]`. `get_item` returns a whole word. `assertz` checks and consumes its first limb, then three drops remove the padding. `set_item` returns the old word, which `dropw` discards. A second initialization fails before writing.

## Step 2. Trace the map key

A fungible asset spans two words. `ID` identifies the asset and `VALUE` carries its amount. In the ID, limb 3 is the faucet prefix and limb 2 combines its suffix with the asset metadata byte. Copy both from the asset itself.

| After                  | Top of stack                              |
| ---------------------- | ----------------------------------------- |
| Entering `balance_key` | `[suffix, prefix, 0, 0, id2, id3, VALUE]` |
| `dup.4 dup.6`          | `[id3, id2, suffix, prefix, ID, VALUE]`   |
| `movup.2 movup.3`      | `[prefix, suffix, id3, id2, ID, VALUE]`   |

`dup.n` copies the element at depth `n`. `movup.n` moves it. The second depth changes after the first instruction. The first four elements of the last row form the map key. Leaving out the amount lets two deposits of different sizes use the same entry.

The getter receives `[amount, 0, 0, 0]` from the map. `movdn.11` moves the amount below the three zeros and the eight asset limbs. The drops remove exactly those eleven elements. Only the amount is returned as a result. The private `balance_key` helper has no `pub` or `@account_procedure`, so a note cannot call it as an account procedure.

## Step 3. Give the package a storage schema

The assembler knows the slot identifiers, but `AccountComponent::from_package` also needs their kinds and initial values. Create this native module. The code attaches a serialized schema to the account package before any scripts link to it. It also supplies the matching native key function.

```rust title="integration/src/bank.rs"
//! The bank's package metadata and the host side of its storage formats.

use std::sync::Arc;

use anyhow::Result;
use miden_client::{
    account::{AccountId, StorageSlotName},
    asset::FungibleAsset,
    Word,
};
use miden_protocol::{
    account::component::{
        AccountComponentMetadata, SchemaType, StorageSchema, StorageSlotSchema, WordSchema,
    },
    utils::serde::Serializable,
    vm::{Package, Section, SectionId},
};

use crate::assembly::assemble;

pub const INITIALIZED: &str = "bank_account::bank::initialized";
pub const BALANCES: &str = "bank_account::bank::balances";

/// MASM declares slot identifiers. Add the schema before linking any dependents.
pub fn bank_package() -> Result<Arc<Package>> {
    let mut bank = assemble("bank-account", None)?;
    let schema = StorageSchema::new([
        (
            StorageSlotName::new(INITIALIZED)?,
            StorageSlotSchema::value(
                "Deposits and withdrawals enabled",
                WordSchema::new_simple_with_default(SchemaType::native_word(), Word::default()),
            ),
        ),
        (
            StorageSlotName::new(BALANCES)?,
            StorageSlotSchema::map(
                "Balance per depositor and asset",
                SchemaType::native_word(),
                SchemaType::native_word(),
            ),
        ),
    ])?;
    let metadata = AccountComponentMetadata::new("bank-account")
        .with_version(bank.version.clone())
        .with_storage_schema(schema);
    Arc::make_mut(&mut bank).sections.push(Section::new(
        SectionId::ACCOUNT_COMPONENT_METADATA,
        metadata.to_bytes(),
    ));
    Ok(bank)
}

pub fn script_package(name: &str, bank: &Arc<Package>) -> Result<Arc<Package>> {
    assemble(name, Some(Arc::clone(bank)))
}

/// Keep both the faucet prefix and its encoded suffix, including asset metadata.
pub fn balance_key(owner: AccountId, asset: FungibleAsset) -> Word {
    let id = asset.to_id_word();
    Word::from([owner.prefix().as_felt(), owner.suffix(), id[3], id[2]])
}
```

A default zero word makes a fresh bank closed. The map uses word keys and word values. A balance of 25 is represented as `[25, 0, 0, 0]`. Keep the two name constants identical to the MASM strings, including the middle `bank` segment.

Replace the crate entry point to expose the new module.

```rust title="integration/src/lib.rs"
pub mod assembly;
pub mod bank;
pub mod helpers;
```

## Step 4. Inspect the new account

Replace the Part 0 interface test. It now checks the procedure count, the schema, the initial flag and an absent map key.

```rust title="integration/tests/interface.rs"
use integration::{
    bank::{bank_package, BALANCES, INITIALIZED},
    helpers::create_testing_account_from_package,
};
use miden_client::{account::{StorageMapKey, StorageSlotName}, Word};
use miden_protocol::vm::TargetType;

#[test]
fn interface() -> anyhow::Result<()> {
    let package = bank_package()?;
    assert_eq!(package.kind, TargetType::AccountComponent);
    assert_eq!(package.procedures_with_attribute("account_procedure").count(), 2);
    assert!(package.get_procedure_root_by_path("bank_account::initialize").is_some());
    assert!(package.get_procedure_root_by_path("bank_account::get_depositor_balance").is_some());
    let bank = create_testing_account_from_package(package, Default::default())?;
    let storage = bank.storage();
    assert_eq!(storage.get_item(&StorageSlotName::new(INITIALIZED)?)?, Word::default());
    let key = StorageMapKey::new(Word::from([1u32, 2, 3, 4]));
    assert_eq!(storage.get_map_item(&StorageSlotName::new(BALANCES)?, key)?, Word::default());
    Ok(())
}
```

```bash
cargo test --locked -p integration --tests
```

You should see **1 passing test** across the integration test files. The test constructs an existing account with `BasicWallet` and `NoAuth` for MockChain. It checks the starting state. We will actually execute `initialize` in Part 6.

:::note Missing metadata
Calling `AccountComponent::from_package` on the plain result of `assemble("bank-account", None)` skips the storage schema. Use `bank_package()` for account construction and pass that same package to `script_package`.
:::

## Next Steps

Continue to [Part 2: Constants and Constraints](./02-constants-constraints.md).

---
sidebar_position: 4
title: "Part 4: Note Scripts"
description: "Move every attached asset into a bank deposit using the active note's sender and a dynamically linked MASM package."
---

# Part 4: Note Scripts

The inline test note from Part 3 accepts one asset. A depositor may have assets from several faucets. This time the note will process all of them and let the bank enforce its rules on each one.

## Step 1. Create a note package

```bash
mkdir -p contracts/deposit-note
```

```toml title="contracts/deposit-note/miden-project.toml"
[package]
name = "deposit-note"
version = "0.1.0"

[lib]
path = "deposit_note.masm"
kind = "note"
namespace = "deposit_note"

[dependencies]
miden-protocol = { version = "0.17.2", linkage = "dynamic" }
bank-account = { path = "../bank-account", version = "0.1.0", linkage = "dynamic" }
```

`kind = "note"` identifies the package. The Rust host registers the bank you assembled and annotated in Part 1. The relative path lets tools such as Miden Verify assemble the dependency directly from the neighboring source directory. At runtime, the consuming account must expose the procedure referenced by the script.

## Step 2. Read the assets and sender

Create the MASM file alongside the manifest.

```masm title="contracts/deposit-note/deposit_note.masm"
use bank_account
use miden::protocol::active_note
use miden::protocol::asset
use {ASSET_SIZE} from miden::protocol::asset

# Up to 16 assets, each occupying two words.
@note_script
@locals(128)
pub proc main()
    locaddr.0 exec.active_note::remove_all_assets
    dup neq.0 assert.err="deposit needs assets"

    # Count down. The remaining count lives just below the 16-element call frame.
    dup neq.0
    while.true
        sub.1
        padw push.0.0
        dup.6 mul.ASSET_SIZE locaddr.0 add exec.asset::load
        exec.active_note::get_sender
        # [suffix, prefix, ID, VALUE, pad(6), remaining]
        call.bank_account::deposit
        dropw dropw dropw dropw
        dup neq.0
    end
    drop
end
```

The note needs no depositor or amount in storage. The creator attaches the assets, and the sender is part of the note metadata. These become available to the script while the bank is consuming the note.

- `@note_script` marks the single entry point selected by `NoteScript::from_package`.
- `@locals(128)` reserves space for up to 16 assets of eight field elements each in this protocol.
- `remove_all_assets` writes the assets to that buffer and returns the count. The first assertion rejects an empty note.
- `get_sender` returns `[suffix, prefix]`. It identifies the account that created the note, while the bank is the active account.

## Step 3. Follow the loop

For two assets, the first iteration decrements the count from 2 to 1 and reads the second asset. The second iteration reads index 0. Multiplying by `ASSET_SIZE` gives the offset in field elements.

| Just before `call`                   | Elements |
| ------------------------------------ | -------- |
| Sender                               | 2        |
| Asset ID and value                   | 8        |
| Padding supplied by `padw push.0.0`  | 6        |
| Remaining count below the call frame | 1        |

The call sees exactly 16 elements. After the call, four `dropw` instructions discard the returned frame and reveal the remaining count. The last `drop` removes the zero that stopped the loop. If the bank rejects any asset, no earlier credit from that transaction commits.

```mermaid
sequenceDiagram
    participant D as Depositor
    participant N as Deposit note
    participant B as Bank
    D->>N: Attach assets
    N->>N: Read assets and sender
    loop Each asset
        N->>B: call deposit
        B->>B: Check sender, asset and limits
        B->>B: Credit ledger and vault
    end
```

## Step 4. Use the package in the test

Replace the entire helper from Part 3. Keep `credit.rs` as it is. This lets you compare the same outcomes with a different note implementation.

```rust title="integration/tests/support/mod.rs"
use integration::{
    bank::script_package,
    helpers::{create_testing_note_from_package, NoteCreationConfig},
};
use miden_client::{
    account::AccountId,
    asset::FungibleAsset,
    note::{Note, NoteAssets},
};
use miden_protocol::assembly::Package;
use std::sync::Arc;

pub fn deposit_note(
    package: &Arc<Package>, sender: AccountId, asset: FungibleAsset,
) -> anyhow::Result<Note> {
    create_testing_note_from_package(
        script_package("deposit-note", package)?,
        sender,
        NoteCreationConfig {
            assets: NoteAssets::new(vec![asset.into()])?,
            ..Default::default()
        },
    )
}
```

```bash
cargo test --locked -p integration --tests -- --nocapture
```

You should see **2 passing tests** across the integration test files. The `credit` test still prints `ledger 1000, vault 1000`. It now constructs the note from `deposit_note.masm`, so a change to that source is picked up on the next run. The complete example also checks two faucets in one note and a second depositor sharing the same vault.

## Next Steps

Continue to [Part 5: Cross-Component Calls](./05-cross-component-calls.md).

---
sidebar_position: 7
title: "Part 7: Creating Output Notes"
description: "Build a 14-element request, bind the payment to the standard P2ID script and verify public and private receipt."
---

# Part 7: Creating Output Notes

Alice has deposited 1,000 units. She wants to withdraw 500. Her request is an input note with no assets. The bank consumes it and creates a **different note**, a Pay-to-ID (P2ID) payment. Only Alice can consume the payment.

## Step 1. Agree on the request

The request and payment have separate serial numbers and storage. The request sender identifies Alice. No field in the request gets to name a different owner. Use these **14 field elements** in the request's storage.

| Index | Content               | How to obtain it                              |
| ----- | --------------------- | --------------------------------------------- |
| 0     | Amount                | Requested base units                          |
| 1     | Reserved              | Zero                                          |
| 2     | Encoded faucet suffix | `asset.to_id_word()[2]`                       |
| 3     | Faucet prefix         | `asset.to_id_word()[3]`                       |
| 4–7   | Payment serial number | A fresh random word in a real client          |
| 8     | Payment tag           | `NoteTag::with_account_target(owner)`         |
| 9     | Payment visibility    | Private 0 or public 1                         |
| 10–13 | P2ID script root      | `P2idNote::script_root()` converted to a word |

The [Walnut bank](https://github.com/walnuthq/miden-playground/tree/bcd9ac066f2c2757ecd8c1cb73d3dc17ff461c0a/apps/api/examples/miden-bank) uses four fields and derives payment information during execution. This example keeps the existing v0.19 client layout so the host can choose the output serial and reconstruct the expected payment before execution. It also keeps the `bank_account::bank` slot names and prefix-first ledger key. Mixing the two formats fails the length check.

Append this producer to `integration/src/bank.rs`.

```rust title="integration/src/bank.rs"
use miden_client::{note::{NoteTag, NoteType, P2idNote}, Felt};

/// The request has no attached assets. Its note sender must be the depositor.
pub fn withdrawal_storage(
    owner: AccountId,
    asset: FungibleAsset,
    serial: Word,
    visibility: NoteType,
) -> Vec<Felt> {
    let id = asset.to_id_word();
    let mut storage = vec![Felt::from(asset.amount()), Felt::ZERO, id[2], id[3]];
    storage.extend_from_slice(serial.as_elements());
    storage.push(Felt::from(NoteTag::with_account_target(owner).as_u32()));
    storage.push(visibility.into());
    storage.extend_from_slice(Word::from(P2idNote::script_root()).as_elements());
    storage
}
```

The tag helps a wallet find the note. The P2ID script enforces the recipient check. A correct tag alone cannot prove who can spend a payment.

## Step 2. Pay the sender from the vault

Add these imports at the top of `bank_account.masm`.

```masm title="contracts/bank-account/bank_account.masm"
use miden::protocol::output_note
use {NOTE_TYPE_PRIVATE, NOTE_TYPE_PUBLIC} from miden::protocol::note
use {NoteSerialNumber, NoteTag, NoteType} from miden::protocol::types
use miden::standards::note::note_tag
use miden::standards::notes::p2id
```

Append the fourth public procedure to the bank. Update the count in `integration/tests/interface.rs` from 3 to 4.

```masm title="contracts/bank-account/bank_account.masm"
# [ID, VALUE, SERIAL, tag, type, pad(2)] -> [pad(16)]
@account_procedure
@locals(4)
pub proc withdraw(asset: Asset, serial: NoteSerialNumber, tag: NoteTag, visibility: NoteType)
    exec.require_initialized
    exec.fungible_asset::validate
    dup.4 neq.0 assert.err="empty withdrawal"
    movup.13
    dup eq.NOTE_TYPE_PUBLIC dup.1 eq.NOTE_TYPE_PRIVATE or
    assert.err="invalid payment type"
    loc_store.0 movup.12 loc_store.1

    exec.active_note::get_sender exec.load_entry
    # [current, 0, 0, 0, KEY, ID, amount, 0, 0, 0, SERIAL, ...]
    dup dup.13 gte assert.err="insufficient balance"
    dup.12 sub exec.save_entry

    # Keep one copy of the asset to attach to the payment.
    dupw.1 dupw.1 exec.native_account::remove_asset dropw
    movupw.2 loc_load.0 loc_load.1 exec.active_note::get_sender
    # [suffix, prefix, tag, type, SERIAL, ID, VALUE, ...]
    dup.1 exec.note_tag::create_account_target dup.3
    assert_eq.err="wrong payment tag"
    exec.p2id::prepare_note exec.output_note::create
    # [index, ID, VALUE, ...]
    movdn.8 exec.output_note::add_asset
    exec.sys::truncate_stack
end
```

Trace the positions before copying the code into a different procedure.

1. The input frame holds eight asset elements, four serial elements, a tag, a visibility value and two padding elements. `movup.13` brings visibility to the top. After storing it, the tag is at depth 12.
2. `active_note::get_sender` supplies the identity used to look up the balance. After `load_entry` the amount is at depth 12. Duplicating the balance moves the amount to depth 13 for `gte`. Once `assert` consumes the comparison, depth 12 holds the amount again.
3. `sub` runs only after the funds check. `save_entry` writes the reduced balance and leaves the asset on the stack. The two `dupw.1` instructions copy both words for `remove_asset`, leaving another copy for the output note.
4. `movupw.2` brings the serial number above the asset. The account reloads the type and tag, fetches the sender and verifies the routing tag against that sender's prefix.
5. `p2id::prepare_note` binds the serial, the standard script and storage `[sender_suffix, sender_prefix, 0, 0]` into the recipient commitment. `output_note::create` returns an index. `movdn.8` moves it behind the asset for `output_note::add_asset`.

A failure after the map write also aborts the transaction. For example, a bad tag cannot leave the ledger debited without a payment.

## Step 3. Decode the request and verify its script root

```bash
mkdir -p contracts/withdraw-request-note
```

```toml title="contracts/withdraw-request-note/miden-project.toml"
[package]
name = "withdraw-request-note"
version = "0.1.0"

[lib]
path = "withdraw_request_note.masm"
kind = "note"
namespace = "withdraw_request_note"

[dependencies]
miden-protocol = { version = "0.17.2", linkage = "dynamic" }
miden-standards = { version = "0.17.2", linkage = "dynamic" }
bank-account = { path = "../bank-account", version = "0.1.0", linkage = "dynamic" }
```

```masm title="contracts/withdraw-request-note/withdraw_request_note.masm"
use bank_account
use miden::protocol::active_note
use miden::standards::notes::p2id

const REQUEST_SIZE = 14

@note_script
@locals(16)
pub proc main()
    exec.active_note::get_initial_num_assets assertz.err="request must carry no assets"
    push.REQUEST_SIZE locaddr.0 exec.active_note::get_bounded_storage
    eq.REQUEST_SIZE assert.err="expected 14 request items"

    # The root starts at an unaligned offset. Compare the entire word in stack order.
    loc_load.13 loc_load.12 loc_load.11 loc_load.10
    procref.p2id::main assert_eqw.err="wrong P2ID script root"

    loc_load.9 loc_load.8 padw loc_loadw_le.4
    # [SERIAL, tag, type]
    loc_load.1 assertz.err="nonzero asset padding"
    push.0.0.0 loc_load.0
    loc_load.3 loc_load.2 push.0.0
    # [ID, VALUE, SERIAL, tag, type]
    call.bank_account::withdraw
    dropw dropw dropw drop drop
end
```

`get_bounded_storage` rejects more than 14 elements before copying. The equality assertion rejects shorter requests. The output serial starts at an aligned word boundary, so `loc_loadw_le.4` loads it in one operation. The root starts at offset 10. Read its four elements individually in reverse push order.

Two checks protect the intended payment format.

- The request compares **all four limbs** with `procref.p2id::main`, the root of the linked standard P2ID entry point. This catches stale or corrupted request data.
- The bank constructs the recipient with the linked `p2id::prepare_note`. Even a different caller cannot supply an arbitrary payment script or target ID to `withdraw`.

The asset uses the encoded suffix directly. Running a constructor that adds metadata to a raw suffix here would encode it twice. The bank validates the reconstructed asset. The call passes 14 arguments, so the script drops 14 returned elements to restore its starting depth.

## Step 4. Set up a fresh chain per payment

Create `integration/tests/flows.rs`. The fixture commits a deposit and a request as synthetic inputs. It tries the request while the bank is closed, then initializes the bank and deposits 1,000. The native balance check reads both the storage map and the vault.

```rust title="integration/tests/flows.rs"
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
    Word,
};
use miden_protocol::errors::MasmError;
use miden_testing::{assert_transaction_executor_error, Auth, MockChain};

struct FundedBank {
    chain: MockChain,
    bank: AccountId,
    depositor: AccountId,
    stranger: AccountId,
    faucet: AccountId,
    valid_request: Note,
}

impl FundedBank {
    async fn new(visibility: NoteType, serial: Word) -> anyhow::Result<Self> {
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
            FungibleAsset::new(faucet, 500)?,
            serial,
            visibility,
        );
        assert_eq!(storage.len(), 14);
        let valid_request = create_testing_note_from_package(
            request,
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
}
```

## Step 5. Verify the actual payment

Append this test to the same file. Build the expected note independently with the standard Rust P2ID constructor. The output header commits to both the details and metadata, including the bank sender, tag and visibility. Comparing the complete header checks more than the number of outputs.

```rust title="integration/tests/flows.rs"
#[tokio::test]
async fn withdraw_test() -> anyhow::Result<()> {
    for visibility in [NoteType::Public, NoteType::Private] {
        // Fixed only for this one synthetic payment per chain.
        let serial = Word::from([11u32, 22, 33, 44]);
        let mut fixture = FundedBank::new(visibility, serial).await?;
        let owner = fixture.depositor;
        let bank = fixture.bank;
        let asset = FungibleAsset::new(fixture.faucet, 500)?;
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
            .expected_output_notes(vec![RawOutputNote::Full(expected.clone())])
            .build()?
            .execute()
            .await?;
        assert_eq!(tx.output_notes().num_notes(), 1);
        assert_eq!(tx.output_notes().get_note(0).header(), expected.header());
        chain.add_pending_executed_transaction(&tx)?;
        chain.prove_next_block()?;
        fixture.check_balance(500)?;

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
        assert_eq!(u64::from(wallet.vault().get_balance(asset.id())?), 500);
        println!("{visibility:?} P2ID consumed, bank 500, depositor 500");
    }
    Ok(())
}
```

```bash
cargo test --locked -p integration --test flows -- --nocapture
```

Expect both lines from one passing test.

```text
Public P2ID consumed, bank 500, depositor 500
Private P2ID consumed, bank 500, depositor 500
```

```bash
cargo test --locked -p integration --tests
```

You should see **8 passing tests** across the integration test files.

:::note Private delivery
For a public payment, MockChain can resolve the full note by ID. For a private payment, the recipient needs its complete details delivered separately. The test passes these with `unauthenticated_input_note` after verifying the output header. P2ID still checks the consuming account in both cases. A fixed serial is suitable only in an isolated test. The standard zero salt and a public request can reveal payment details. Private storage alone does not guarantee anonymity.
:::

## Next Steps

Continue to [Part 8: Complete Flows](./08-complete-flows.md).

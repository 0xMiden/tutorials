---
sidebar_position: 8
title: "Part 8: Complete Flows"
description: "Compare a MASM ledger query to committed storage, trace the complete payment and run the companion regression suite."
---

# Part 8: Complete Flows

The sender starts with an empty wallet in our test chain. A synthetic input note supplies the initial 1,000 units. The bank later pays out 500. Track the value in each location before looking at the code again.

## The deposit flow

```mermaid
sequenceDiagram
    participant H as Rust host
    participant N as Deposit note
    participant B as Bank
    participant C as MockChain
    H->>B: Initialize with transaction script
    B->>C: Commit flag 1
    H->>N: Consume the 1000 unit input
    N->>B: Call deposit with sender and asset
    B->>B: Validate, credit ledger, add to vault
    B->>C: Commit deposit
    H->>C: Read ledger and vault
```

The ledger and vault both read 1,000 here because only one depositor has supplied this asset. The ledger partitions claims by depositor. The vault aggregates assets by ID. With other depositors or bank-owned fee reserves, comparing an individual balance to the entire vault would give the wrong answer.

## The withdrawal flow

```mermaid
sequenceDiagram
    participant R as Request note
    participant B as Bank
    participant P as P2ID note
    participant W as Wallet
    R->>R: Check length and standard script root
    R->>B: Call withdraw for 500
    B->>B: Read sender and debit the matching entry
    B->>P: Move 500 from vault into payment
    alt Public
        W->>P: Resolve by committed ID
    else Private
        W->>P: Supply full details received off chain
    end
    P->>P: Check target ID
    P->>W: Credit 500 to the depositor
```

| Checkpoint           | Ledger | Bank vault | Pending P2ID assets | Wallet vault |
| -------------------- | -----: | ---------: | ------------------: | -----------: |
| Initialized          |      0 |          0 |                   0 |            0 |
| Deposit committed    |  1,000 |      1,000 |                   0 |            0 |
| Withdrawal committed |    500 |        500 |                 500 |            0 |
| Payment consumed     |    500 |        500 |                   0 |          500 |

## Step 1. Ask the bank for the balance in MASM

Part 7 checked committed storage from Rust. You can also ask the account for the new balance inside the withdrawal transaction. Input notes run first, so the transaction script should see **500**. This additional assertion tests the exported getter, the call frame and the timing of the change.

Append this function to `integration/tests/flows.rs`.

```rust title="integration/tests/flows.rs"
use miden_protocol::assembly::Package;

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
```

The getter ignores the asset amount. Push a zero value word, then the ID's prefix and encoded suffix followed by its two zero limbs. Push the owner prefix and suffix last. The stack now begins with `[suffix, prefix, ID, VALUE]`. The bank returns the balance on top. The comparison consumes it and the nine drops below it restore the initial stack depth.

## Step 2. Run the query after the withdrawal

In `withdraw_test` in `flows.rs`, insert this line between `.authenticated_input_note(fixture.valid_request.id())` and `.expected_output_notes(...)`.

```rust
.tx_script(check_ledger(bank_package()?.as_ref(), owner, asset, 500)?)
```

```bash
cargo test --locked -p integration --test flows -- --nocapture
```

Expect the same two lines as in Part 7.

```text
Public P2ID consumed, bank 500, depositor 500
Private P2ID consumed, bank 500, depositor 500
```

Try replacing `500` in just the inserted line with `501`. The test should fail at `unexpected ledger balance`. Restore `500`, then run all your tests.

```bash
cargo test --locked -p integration --tests
```

You should see **8 passing tests** across the integration test files.

## Step 3. Export your four packages

Copy the native exporter into your lab. It uses the same `bank_package` and `script_package` functions as the tests. It writes the assembled packages under `target/miden` or `$CARGO_TARGET_DIR/miden`.

```bash
mkdir -p integration/src/bin
cp "$SOURCE/integration/src/bin/assemble.rs" integration/src/bin/
cargo run --locked --bin assemble
```

```text
bank-account (account-component)
deposit-note (note)
init-tx-script (transaction-script)
withdraw-request-note (note)
```

## Step 4. Compare with the complete example

The eight lab tests include the deliberately broken links. The [companion example](https://github.com/0xMiden/tutorials/tree/main/examples/miden-bank) organizes its tests differently and includes additional rejection cases. The following commands run in that checkout and leave your shell in the lab.

```bash
(
  cd "$SOURCE" || exit 1
  cargo test --locked -p integration
  cargo build --locked --bins
)
```

| Test file          | What to look for                                                                                                              |
| ------------------ | ----------------------------------------------------------------------------------------------------------------------------- |
| `packages.rs`      | Serialized packages load again, dependencies and entry-point digests match                                                    |
| `init_test.rs`     | Repeated initialization fails, and a signed bank requires its owner                                                           |
| `deposit_test.rs`  | Two assets, two depositors, correct metadata, cumulative credits and rejected deposits                                        |
| `withdraw_test.rs` | P2ID consumption, wrong recipient, insufficient balance, mismatched sender, malformed storage, wrong root, tag and visibility |

The companion suite checks the **specific** assertion for each rejected transaction. A missing dependency or malformed call frame cannot satisfy the overdraft test. Check the first failing assertion before comparing the final balances.

## Where to go next

- [Review the four contracts](https://github.com/0xMiden/tutorials/tree/main/examples/miden-bank/contracts) and the [integration tests](https://github.com/0xMiden/tutorials/tree/main/examples/miden-bank/integration/tests).
- Read the [MockChain guide](https://docs.miden.xyz/next/builder/tutorials/helpers/testing/), [debugging guide](https://docs.miden.xyz/next/builder/tutorials/helpers/debugging/) and [common pitfalls](https://docs.miden.xyz/next/builder/tutorials/helpers/pitfalls/).
- Try a second deposit of 7 units from the same sender and predict the two balances. The test helper uses a deterministic serial number, so repeating the original 1,000 units would recreate the spent note.

The local lab ends here. Building the binaries does not run them. The optional testnet clients in the companion project submit transactions, use an owner keystore and wait for native token funding when needed. See the [network instructions](https://github.com/0xMiden/tutorials/tree/main/examples/miden-bank#optional-testnet-clients) before using them.

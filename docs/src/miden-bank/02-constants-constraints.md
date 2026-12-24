---
sidebar_position: 2
title: "Part 2: Constants and Constraints"
description: "Put bounds on a single deposit and a cumulative balance, then exercise the assertions on MockChain."
---

# Part 2: Constants and Constraints

A user has 40 units and sends another 2. The new balance should be 42. A transfer of 1,000,001 units must fail even when the previous balance is zero. A transfer of one unit must also fail when the ledger is already full.

## Step 1. Bound the addition

Add this import at the top of the account file.

```masm title="contracts/bank-account/bank_account.masm"
use {FUNGIBLE_ASSET_MAX_AMOUNT} from miden::protocol::asset
```

Append this code to the account. `credit` is the calculation we'll keep. `preview_credit` is a temporary public entry point so you can test the calculation before a deposit note exists.

```masm title="contracts/bank-account/bank_account.masm"
const MAX_DEPOSIT = 1000000

# [amount, current] -> [updated]. Check before adding so the field cannot wrap.
proc credit()
    dup lte.MAX_DEPOSIT assert.err="deposit limit exceeded"
    dup neq.0 assert.err="empty deposit"
    dup push.FUNGIBLE_ASSET_MAX_AMOUNT swap sub
    # [maximum - amount, amount, current]
    dup.2 gte assert.err="balance limit exceeded"
    add
end

# Temporary test entry point, removed in Part 3.
@account_procedure
pub proc preview_credit(amount: felt, current: felt) -> felt
    exec.credit
    exec.sys::truncate_stack
end
```

The per-deposit cap is a bank rule in base units. The cumulative bound comes from the protocol and equals `2^63 - 2^31`, or 9,223,372,034,707,292,160. The calculation first checks that the amount is positive and at most one million. Subtracting that amount from the protocol maximum is therefore safe.

| Instruction                                   | Stack for a credit of 2 to a balance of 40 |
| --------------------------------------------- | ------------------------------------------ |
| Entry                                         | `[2, 40]`                                  |
| `dup push.FUNGIBLE_ASSET_MAX_AMOUNT swap sub` | `[maximum - 2, 2, 40]`                     |
| `dup.2 gte assert`                            | `[2, 40]`                                  |
| `add`                                         | `[42]`                                     |

Checking `current <= maximum - amount` before adding prevents modular arithmetic from hiding overflow. If an assertion fails, execution stops. There is no successful transaction to commit.

## Step 2. Update the interface test

In `integration/tests/interface.rs` change the expected export count from 2 to 3. Run this part's tests with the temporary export still present.

## Step 3. Run a small transaction script

Create `integration/tests/credit.rs`. The inline transaction script pushes the current balance first, then the amount. `call` invokes the public procedure on the active account. The test checks the precise failed assertion, so a broken link cannot count as a successful rejection.

```rust title="integration/tests/credit.rs"
use integration::{bank::bank_package, helpers::create_testing_account_from_package};
use miden_client::asset::FungibleAsset;
use miden_protocol::errors::MasmError;
use miden_standards::code_builder::CodeBuilder;
use miden_testing::{assert_transaction_executor_error, MockChain};

#[tokio::test]
async fn limits() -> anyhow::Result<()> {
    let package = bank_package()?;
    let bank = create_testing_account_from_package(package.clone(), Default::default())?;
    let mut builder = MockChain::builder();
    builder.add_account(bank.clone())?;
    let chain = builder.build()?;
    let max = u64::from(FungibleAsset::MAX_AMOUNT);
    for (current, amount, error) in [
        (0, 1_000_001, "deposit limit exceeded"),
        (max, 1, "balance limit exceeded"),
        (40, 0, "empty deposit"),
    ] {
        let code = format!(r#"
            use bank_account
            @transaction_script
            pub proc main()
                push.{current}.{amount}
                call.bank_account::preview_credit
                drop drop
            end
        "#);
        let script = CodeBuilder::new()
            .with_warnings_as_errors(true)
            .with_dynamically_linked_package(package.as_ref())?
            .compile_tx_script(code)?;
        let result = chain.build_transaction(bank.id()).tx_script(script)
            .build()?.execute().await;
        assert_transaction_executor_error!(result, MasmError::new(error));
    }
    Ok(())
}
```

```bash
cargo test --locked -p integration --tests
```

You should see **2 passing tests** across the integration test files. The `limits` test runs three transactions. All three are expected to fail. The Rust test passes only if each execution reaches its own guard.

The limits apply to an individual credit and to one depositor's balance for one asset. The vault also enforces its own bound on the total amount of that asset held for all depositors.

## Next Steps

Continue to [Part 3: Asset Management](./03-asset-management.md).

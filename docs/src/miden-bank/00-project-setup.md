---
sidebar_position: 0
title: "Part 0: Project Setup"
description: "Start a minimal Cargo workspace, assemble a MASM component from source and check its first export."
---

# Part 0: Project Setup

You'll start with a single procedure and a test. By the end of the walkthrough you'll have four packages, a bank with a vault and a ledger, and tests for public and private payments. Each part changes the same project. Keep the tests as you go, replacing a file only when instructed.

## What runs where

| Piece              | Runs in       | Job                                                      |
| ------------------ | ------------- | -------------------------------------------------------- |
| Account component  | Miden VM      | Enforce the bank's rules and change its state            |
| Note scripts       | Miden VM      | Handle incoming assets and withdrawal requests           |
| Transaction script | Miden VM      | Initialize the bank                                      |
| Native Rust        | Your computer | Assemble MASM, construct the account and drive MockChain |

Use Rust 1.100.1, Cargo and your platform's native build tools. You'll need access to the crate registry on the first build. No node, faucet, wallet or network account is needed. All transactions in this walkthrough run on an isolated MockChain.

## Step 1. Prepare a workspace

Use a fresh directory. Get a checkout of [tutorials](https://github.com/0xMiden/tutorials) with the MASM bank example. If you have that checkout already, begin at its root and skip the next two commands.

```bash
git clone https://github.com/0xMiden/tutorials.git
cd tutorials
```

From the repository root, copy only the native manifests, lock, toolchain selection and two utility modules. These commands create a sibling directory. Keep this shell open so `SOURCE` stays available.

```bash
export SOURCE="$PWD/examples/miden-bank"
mkdir ../bank-lab
cp rust-toolchain.toml ../bank-lab/
cd ../bank-lab
mkdir -p contracts/bank-account integration/src integration/tests
cp "$SOURCE/Cargo.toml" "$SOURCE/Cargo.lock" .
cp "$SOURCE/integration/Cargo.toml" integration/
cp "$SOURCE/integration/src/assembly.rs" "$SOURCE/integration/src/helpers.rs" integration/src/
rustc --version
```

Expect `rustc 1.100.1`. Run all subsequent commands from `bank-lab`. If you reopen your shell, set `SOURCE` to the absolute path of the companion `examples/miden-bank` directory again.

`assembly.rs` loads a project's manifest and supplies the core library, transaction kernel, protocol and standards from an in-memory registry. It treats assembler warnings as errors. `helpers.rs` handles native account and note construction. Its test helpers use synthetic data. You won't call the separate network client setup.

Create the integration library entry point.

```rust title="integration/src/lib.rs"
pub mod assembly;
pub mod helpers;
```

## Step 2. Declare the first package

Each package gets one manifest and one MASM file. Create both files below. The package name uses a hyphen, while `namespace` specifies the name other MASM modules import.

```toml title="contracts/bank-account/miden-project.toml"
[package]
name = "bank-account"
version = "0.1.0"

[lib]
path = "bank_account.masm"
kind = "account-component"
namespace = "bank_account"

[dependencies]
miden-protocol = { version = "0.17.2", linkage = "dynamic" }
miden-standards = { version = "0.17.2", linkage = "dynamic" }
miden-core = { version = "0.36", linkage = "dynamic" }
```

The Cargo lock selects assembler and VM 0.36.7, client and SQLite store 0.19.1, and protocol, standards and testing 0.19.0. The embedded protocol and standards libraries declare **MASM package version 0.17.2** in those crates. The dependency table above resolves those package names inside the registry. Keep the Cargo versions in the copied lock.

For the first assembly check, export a procedure that returns one field element (a `felt`). We'll replace it in Part 1.

```masm title="contracts/bank-account/bank_account.masm"
use miden::core::sys

@account_procedure
pub proc version() -> felt
    push.1
    exec.sys::truncate_stack
end
```

`push.1` puts a one on top of the operand stack. Account calls return a 16-element frame. `truncate_stack` removes overflow while preserving the result at the top. The `@account_procedure` attribute identifies the procedure as part of the account interface.

## Step 3. Check what the assembler exported

Create a test that assembles the source every time. `ProjectTargetSelector::Library` in `assembly.rs` selects the manifest's `[lib]` target. The target's `kind` still distinguishes an account component from a note or transaction script.

```rust title="integration/tests/interface.rs"
use integration::assembly::assemble;
use miden_protocol::vm::TargetType;

#[test]
fn interface() -> anyhow::Result<()> {
    let package = assemble("bank-account", None)?;
    assert_eq!(package.kind, TargetType::AccountComponent);
    assert_eq!(package.procedures_with_attribute("account_procedure").count(), 1);
    assert!(package.get_procedure_root_by_path("bank_account::version").is_some());
    Ok(())
}
```

```bash
cargo test --locked -p integration --tests
```

You should see **1 passing test** across the integration test files. The first native build can take several minutes. Look for `test interface ... ok`. No `.masp` file has to exist on disk.

:::tip Diagnosing your first build
If Cargo wants to change the lock, check that both manifests and the lock came from the same checkout. If assembly cannot find a file, check `[lib].path` relative to the manifest. A misspelled `namespace` lets the file assemble but breaks the procedure lookup in the test.
:::

You now have a native harness and a real MASM export. The next step is to give the account persistent state.

## Next Steps

Continue to [Part 1: Account Components and Storage](./01-account-components.md).

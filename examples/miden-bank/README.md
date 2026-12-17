# Miden Bank

Companion code for the **Building a Bank with Miden Rust** tutorial.

**[Read the tutorial](https://docs.miden.xyz/builder/tutorials/miden-bank/)**

## Quick Start

Build all contracts:

Use `--release`: compiler 0.11.0 cannot lower the SDK's asset-composition enum
in this contract's development build (`cf.switch`); release optimization handles it.

```bash
midenup install
miden --version
(cd contracts/bank-account && miden build --release)
(cd contracts/deposit-note && miden build --release)
(cd contracts/withdraw-request-note && miden build --release)
(cd contracts/init-tx-script && miden build --release)
```

Run integration tests:

```bash
cargo test -p integration
```

## Prerequisites

- Rust 1.100.1 for native builds and `nightly-2026-09-01` for contracts
- [Miden CLI](https://docs.miden.xyz/builder/get-started/) (`midenup` 1.3.0 or later)

The repository's `rust-toolchain.toml` selects Rust 1.100.1 for the integration
crate, which uses client and SQLite store 0.19.1 and protocol 0.19.0.
`contracts/rust-toolchain.toml` selects nightly with the `wasm32-wasip2` target.
The bank's `miden-toolchain.toml` selects Miden toolchain 0.17.0 (compiler 0.11.0)
for contract SDK `miden` 0.15.0. Use a fresh client database and rebuild the
contract packages when upgrading.

## Testnet and fees

Run `cargo run --bin initialize` on testnet. Keep the same store and keystore,
then pass the hexadecimal bank ID it prints to `cargo run --bin deposit -- <BANK_ACCOUNT_ID>`.
When prompted, request a public P2ID from the testnet faucet for the displayed
account ID. The helper consumes the note and waits for commitment. Initialization
skips funding if fees are zero. The depositor still needs native tokens for the
deposit. Neither binary makes an automatic faucet request.

The deposit binary attaches 1,000 native base units to the deposit note. Both binaries wait for the transactions to be committed and verify the resulting storage before reporting success. The native development profile enables optimizations so local proving stays within the network reference-block window.

The live bank uses `AuthSingleSig` with Falcon512Poseidon2. Its owner key is saved in `keystore/`, and the client signs bank transactions with that key. Keep this keystore when running the deposit binary against the bank. `NoAuth` is used only in the isolated MockChain tests; adding `BasicWallet` to a live bank without authentication would let anyone spend its vault assets.

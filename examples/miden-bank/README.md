# Miden Bank

[Build the bank in nine parts](https://docs.miden.xyz/next/builder/tutorials/miden-bank/) or run the completed example here. Four MASM libraries implement the bank, two notes and an initialization script. Native Rust assembles the packages, builds transactions and runs MockChain.

## Run locally

From `examples/miden-bank` in the tutorials checkout, use Rust 1.100.1 (selected by the repository) and a native linker. The first run downloads the locked crates. No node, keys, funds, contract compiler or nightly toolchain are needed.

```bash
cargo run --locked --bin assemble
cargo test --locked -p integration
cargo build --locked --bins
```

The first command writes `bank-account.masp`, `deposit-note.masp`, `init-tx-script.masp` and `withdraw-request-note.masp` under `target/miden` (or `$CARGO_TARGET_DIR/miden`). Tests and clients always reassemble from source in memory. An exported file can never mask an edit. After the first build, add `--offline` to Cargo commands to use the cached dependencies.

The lock pins the assembler and VM to 0.36.7, protocol, standards, testing and transaction crates to 0.19.0, and the client and SQLite store to 0.19.1. The MASM projects resolve against the packages embedded by these crates. The protocol and standards **MASM manifests** bundled in 0.19.0 declare the version 0.17.2. The registry also supplies core and the transaction kernel. The existing lock includes `midenc-hir-type` for the assembler's type definitions. No `midenc` executable runs. The host adds account component metadata before registering the bank as a dynamic dependency of each script.

## Follow the state

- `initialize` changes `bank_account::bank::initialized` from the zero word to `[1, 0, 0, 0]` once.
- A deposit note moves each fungible asset to the vault. The account checks the depositor against the active note sender. The limit is 1,000,000 base units per asset per deposit, with a separate cumulative limit of `FungibleAsset::MAX_AMOUNT`.
- `bank_account::bank::balances` maps `[sender_prefix, sender_suffix, asset_id[3], asset_id[2]]` to `[amount, 0, 0, 0]`. Use `to_id_word()` to preserve the metadata byte in limb 2.
- A withdrawal request carries no assets. Use `integration::bank::withdrawal_storage` with a fresh output serial. The account derives the owner from the note sender and pays that owner through the standard P2ID script. Deliver the complete private note to the recipient off chain. The example uses zero P2ID salt and makes no anonymity guarantee.

| Request positions | Contents                                           |
| ----------------- | -------------------------------------------------- |
| 0–3               | Amount, zero, encoded faucet suffix, faucet prefix |
| 4–7               | P2ID output serial number                          |
| 8                 | Account target tag for the sender                  |
| 9                 | Payment visibility, private 0 or public 1          |
| 10–13             | Standard P2ID script root                          |

The test `signed_bank_pays_fees_from_its_reserve` runs a signed bank on MockChain with a positive base fee. It checks the fee notes for funding, initialization and deposit. The depositor gets the full 1,000 units on the ledger. The vault also holds the bank's remaining fee reserve.

The [Walnut Playground example](https://github.com/walnuthq/miden-playground/tree/bcd9ac066f2c2757ecd8c1cb73d3dc17ff461c0a/apps/api/examples/miden-bank) informed the design and test scenarios. This implementation preserves the tutorial's v0.19 client layout, including both slot names, key order and 14 fields. Walnut's four fields omit the serial, tag and root and use a raw faucet ID. Its requests and storage keys are incompatible here. The request checks the supplied root against `procref.p2id::main`. The bank independently builds the payment with `p2id::prepare_note`. Rebuild all four packages together and use a fresh account when changing the code.

## Optional testnet clients

The local commands above never submit transactions. The following **do**. Check [network compatibility](https://docs.miden.xyz/next/builder/tools/network/#network-availability) first. Use a fresh test-only store and keystore, then keep both between runs.

```bash
cargo run --locked --bin initialize
cargo run --locked --bin deposit -- <BANK_ACCOUNT_ID>
```

Replace the placeholder with the hexadecimal ID printed by `initialize`. The live bank combines `BasicWallet` with `AuthSingleSig` (Falcon512Poseidon2). The client saves the owner's key in `keystore/` and signs bank transactions. A wallet can spend vault assets, so the owner must review scripts and notes. The `NoAuth` fixture is for isolated tests only.

Both clients sync, wait for commitments and check storage. When prompted, request a public native-token P2ID for the displayed account from the testnet faucet. The clients never request funds automatically. Initialization skips funding on a zero-fee network. Leave enough in the bank for its own fees. The new depositor needs 1,000 native base units plus fees. The optimized development profile keeps local proving within the reference-block window.

### Verify a public account or note

[Miden Verify 0.9.0](https://github.com/walnuthq/miden-verify/releases/tag/v0.9.0) uploads the MASM files and manifests under `contracts/`. Each script points to `../bank-account` so the verifier can resolve the dependency from source. From `examples/miden-bank`, set `BANK_ID` to the account ID printed by `initialize` and `NOTE_ID` to the deposit note ID printed by `deposit`.

```bash
miden-verify "$BANK_ID" --network-id mtst --project-path contracts --entrypoint bank-account
miden-verify "$NOTE_ID" --network-id mtst --project-path contracts --entrypoint deposit-note
```

For a public withdrawal request, use its note ID and `--entrypoint withdraw-request-note`. The initialization script runs inside a transaction and has no note ID.

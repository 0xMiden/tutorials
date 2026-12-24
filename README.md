# miden-tutorials

The goal of this repository is to provide clear and practical examples for interacting with the **Miden Rollup**. These examples are designed to ensure a smooth onboarding experience for developers exploring Miden's capabilities.

The tutorials target **Miden v0.19** with Rust client and SQLite store 0.19.1,
protocol 0.19.0, and Web and React SDKs 0.19.1. Run `yarn tutorials` against
testnet or `TUTORIAL_NETWORK=devnet yarn tutorials` against devnet. Use fresh
client databases when upgrading. The bank contracts use MASM with assembler 0.36.7
and run locally on MockChain. See the [bank build instructions](examples/miden-bank/README.md).

This repository is organized into several parts:

1. **docs**, contains the README files for the tutorials and guides.
2. **examples**, contains complete example projects (e.g., Miden Bank with MASM and a native Rust client).
3. **masm**, contains the Miden assembly notes, accounts, and scripts used in the examples.
4. **rust-client**, contains examples for interacting with the Miden Rollup using **Rust**.
5. **web-client**, contains examples for interacting with the Miden Rollup in the browser.

## Documentation

[0xMiden/docs](https://github.com/0xMiden/docs) imports the tutorials from
`docs/src` on `main`. Build the Docusaurus preview and compile the Rust examples
in the Markdown files starting at the repository root.

```bash
cd docs
npm ci
npm run build:dev
cargo test --doc --release --locked -- --test-threads=1
```

---
sidebar_position: 4
title: "Building a Bank with Miden Assembly"
description: "Build a bank in MASM and use native Rust and MockChain to test deposits, limits and public and private P2ID withdrawals."
---

# Building a Bank with Miden Assembly

A depositor sends 1,000 units to a bank and later asks for 500 back. How does the bank know who to pay? What should change in its vault and in its records? In nine parts you'll build the four MASM packages that answer those questions and test them on a local MockChain.

## What You'll Build

| Part | Topic                                                    | What you'll verify                                           |
| ---- | -------------------------------------------------------- | ------------------------------------------------------------ |
| 0    | [Project Setup](./00-project-setup.md)                   | A package assembled from a single MASM file                  |
| 1    | [Account Components](./01-account-components.md)         | A flag and a map with a separate key per depositor and asset |
| 2    | [Constants & Constraints](./02-constants-constraints.md) | Rejection of an excessive credit                             |
| 3    | [Asset Management](./03-asset-management.md)             | Agreement between the vault and a depositor's balance        |
| 4    | [Note Scripts](./04-note-scripts.md)                     | A deposit note that passes assets and its sender to the bank |
| 5    | [Cross-Component Calls](./05-cross-component-calls.md)   | Package dependencies, stack order and missing exports        |
| 6    | [Transaction Scripts](./06-transaction-scripts.md)       | One-time initialization and owner authorization              |
| 7    | [Output Notes](./07-output-notes.md)                     | Public and private P2ID payments to the sender               |
| 8    | [Complete Flows](./08-complete-flows.md)                 | A MASM balance query and end-to-end tests                    |

## Prerequisites

You'll need Rust 1.100.1 with Cargo, a native linker, basic Rust and some familiarity with [accounts, notes and transactions](https://docs.miden.xyz/next/builder/get-started/). The tutorial introduces MASM stack operations as you use them. Rust assembles the packages and hosts the tests. All four contracts run as MASM.

The project locks the assembler and VM to 0.36.7, the protocol and standards crates to 0.19.0, and the client and SQLite store to 0.19.1. You can finish every step without a node, wallet, network funds or a separate contract toolchain.

## Tutorial Cards

import DocCard from '@theme/DocCard';
import {useDoc} from '@docusaurus/plugin-content-docs/client';

export const BankDocCard = ({item}) => {
const {metadata} = useDoc();
const sectionPath = metadata.permalink.replace(/\/$/, '');
  return <DocCard item={{...item, href: `${sectionPath}/${item.href}`}} />;
};

<div className="row">
  <div className="col col--6">
    <BankDocCard
      item={{
        type: 'link',
        href: 'project-setup',
        label: 'Part 0: Project Setup',
        description: 'Assemble a first MASM package in a small Cargo workspace.',
      }}
    />
  </div>
  <div className="col col--6">
    <BankDocCard
      item={{
        type: 'link',
        href: 'account-components',
        label: 'Part 1: Account Components',
        description: 'Define named slots and read a balance by depositor and asset.',
      }}
    />
  </div>
</div>

<div className="row">
  <div className="col col--6">
    <BankDocCard
      item={{
        type: 'link',
        href: 'constants-constraints',
        label: 'Part 2: Constants & Constraints',
        description: 'Check the deposit and balance limits and trigger a rejection.',
      }}
    />
  </div>
  <div className="col col--6">
    <BankDocCard
      item={{
        type: 'link',
        href: 'asset-management',
        label: 'Part 3: Asset Management',
        description: 'Handle fungible assets with vault operations and balance tracking.',
      }}
    />
  </div>
</div>

<div className="row">
  <div className="col col--6">
    <BankDocCard
      item={{
        type: 'link',
        href: 'note-scripts',
        label: 'Part 4: Note Scripts',
        description: 'Write scripts that execute when notes are consumed.',
      }}
    />
  </div>
  <div className="col col--6">
    <BankDocCard
      item={{
        type: 'link',
        href: 'cross-component-calls',
        label: 'Part 5: Cross-Component Calls',
        description: 'Follow a call through the manifest and diagnose broken links.',
      }}
    />
  </div>
</div>

<div className="row">
  <div className="col col--6">
    <BankDocCard
      item={{
        type: 'link',
        href: 'transaction-scripts',
        label: 'Part 6: Transaction Scripts',
        description: 'Write scripts for account initialization and owner operations.',
      }}
    />
  </div>
  <div className="col col--6">
    <BankDocCard
      item={{
        type: 'link',
        href: 'output-notes',
        label: 'Part 7: Creating Output Notes',
        description: 'Create P2ID notes programmatically for withdrawals.',
      }}
    />
  </div>
</div>

<div className="row">
  <div className="col col--6">
    <BankDocCard
      item={{
        type: 'link',
        href: 'complete-flows',
        label: 'Part 8: Complete Flows',
        description: 'Check the ledger, vault and recipient wallet after each transfer.',
      }}
    />
  </div>
</div>

## Source Code

Start with [Part 0](./00-project-setup.md) to build the bank in a separate directory. To try the completed [example](https://github.com/0xMiden/tutorials/tree/main/examples/miden-bank) directly, run these commands from a new directory.

```bash
git clone https://github.com/0xMiden/tutorials.git
cd tutorials/examples/miden-bank
cargo run --locked --bin assemble
cargo test --locked -p integration
```

:::note Optional network clients
The separate `initialize` and `deposit` binaries submit signed testnet transactions. Check [network compatibility](https://docs.miden.xyz/next/builder/tools/network/#network-availability) before use. Keep the same keystore and database. Fund each account with native tokens for its fees when prompted. The depositor also needs 1,000 base units to deposit. See the [example README](https://github.com/0xMiden/tutorials/tree/main/examples/miden-bank#optional-testnet-clients).
:::

## Supplementary Guides

These standalone guides complement the tutorial:

- **[Testing with MockChain](https://docs.miden.xyz/next/builder/tutorials/helpers/testing/)** - Learn to test your contracts
- **[Debugging](https://docs.miden.xyz/next/builder/tutorials/helpers/debugging/)** - Troubleshoot common issues
- **[Common Pitfalls](https://docs.miden.xyz/next/builder/tutorials/helpers/pitfalls/)** - Avoid known gotchas

## Getting Help

If you get stuck during this tutorial:

- Check the [Miden Docs](https://docs.miden.xyz) for detailed technical references
- Join the [Build On Miden](https://t.me/BuildOnMiden) Telegram community for support
- Review the complete code in the [examples/miden-bank](https://github.com/0xMiden/tutorials/tree/main/examples/miden-bank) directory

Ready to build your first Miden banking application? Let's get started with [Part 0: Project Setup](./00-project-setup.md)!

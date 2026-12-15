---
sidebar_position: 4
title: "Building a Bank with Miden Rust"
description: "Learn Miden Rust compiler fundamentals by building a complete banking application with deposits, withdrawals, and asset management."
---

# Building a Bank with Miden Rust

Welcome to the **Miden Rust Compiler Tutorial**! This hands-on guide teaches you how to build smart contracts on Miden using Rust by walking through a complete banking application.

## What You'll Build

You'll create a **banking system** consisting of:

- **Bank Account Component**: A smart contract that manages depositor balances and vault operations
- **Deposit Note**: A note script that processes deposits into the bank
- **Withdraw Request Note**: A note script that requests withdrawals from the bank
- **Initialization Script**: A transaction script to initialize the bank

The tutorial includes runnable tests where appropriate — some parts are setup-only or conceptual, with setup tests in Parts 0–2 and transaction tests once the required contracts are in place.

:::note Version and fee setup
The bank contracts use `miden = "=0.15.0"` with compiler 0.11.0 from Miden toolchain 0.17.0. The asset layout examples refer to that compiler's protocol. The native tests and testnet binaries use Rust client 0.19.1 and protocol 0.19.0.

The companion MockChain tests cover initialization, deposit, deposit rejection, and withdrawal. Live testnet transactions also need native tokens for fees. When funding is required, the live binaries print each new account ID and wait for an externally requested public P2ID funding note, then consume it before proceeding.
:::

## Tutorial Structure

This tutorial is designed for hands-on learning. Each part builds on the previous one, and every part includes:

- **What You'll Build** - Clear objectives for the section
- **Step-by-step code** - Progressively building functionality
- **Verification steps** - Runnable tests, build checks, or code review
- **Complete code** - Full code listing for reference

### Parts Overview

| Part       | Topic                                                    | What You'll Build                   |
| ---------- | -------------------------------------------------------- | ----------------------------------- |
| **Part 0** | [Project Setup](./00-project-setup.md)                   | Create project with `miden new`     |
| **Part 1** | [Account Components](./01-account-components.md)         | Bank struct with storage            |
| **Part 2** | [Constants & Constraints](./02-constants-constraints.md) | Business rules and validation       |
| **Part 3** | [Asset Management](./03-asset-management.md)             | Deposit logic with balance tracking |
| **Part 4** | [Note Scripts](./04-note-scripts.md)                     | Deposit note for receiving assets   |
| **Part 5** | [Cross-Component Calls](./05-cross-component-calls.md)   | How bindings enable calls           |
| **Part 6** | [Transaction Scripts](./06-transaction-scripts.md)       | Initialization script               |
| **Part 7** | [Output Notes](./07-output-notes.md)                     | Withdraw with P2ID output           |
| **Part 8** | [Complete Flows](./08-complete-flows.md)                 | End-to-end verification             |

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
        description: 'Create your project with miden new and understand the workspace structure.',
      }}
    />
  </div>
  <div className="col col--6">
    <BankDocCard
      item={{
        type: 'link',
        href: 'account-components',
        label: 'Part 1: Account Components',
        description: 'Learn #[component], StorageValue storage, and StorageMap for managing state.',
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
        description: 'Define business rules with constants and validate with assertions.',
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
        description: 'Call account methods from note scripts via bindings.',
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
        description: 'Walk through end-to-end deposit and withdraw operations.',
      }}
    />
  </div>
</div>

## Prerequisites

Before starting this tutorial, ensure you have:

- Completed the [Get Started guide](https://docs.miden.xyz/builder/get-started/) (familiarity with `midenup`, `miden new`, basic tooling)
- Basic understanding of Miden concepts (accounts, notes, transactions)
- Rust programming experience

:::tip No Miden Rust Experience Required
This tutorial assumes no prior experience with the Miden Rust compiler. We'll explain each concept as we encounter it.
:::

## Concepts Covered

This tutorial covers the following Miden Rust compiler features:

| Concept                      | Description                                                       | Part |
| ---------------------------- | ----------------------------------------------------------------- | ---- |
| `#[component]`               | Define account components with storage                            | 1    |
| Storage Types                | `StorageValue` for single values, `StorageMap` for key-value data | 1    |
| Constants                    | Define compile-time business rules                                | 2    |
| Assertions                   | Validate conditions and handle errors                             | 2    |
| Asset Handling               | Add and remove assets from account vaults                         | 3    |
| `#[note]` + `#[note_script]` | Note struct/impl pattern for scripts consumed by accounts         | 4    |
| Cross-Component Calls        | Call account methods from note scripts                            | 5    |
| `#[tx_script]`               | Transaction scripts for account operations                        | 6    |
| Output Notes                 | Create notes programmatically                                     | 7    |

## Source Code

The complete source code for this tutorial is available in the [examples/miden-bank](https://github.com/0xMiden/tutorials/tree/main/examples/miden-bank) directory of this repository:

```bash title=">_ Terminal"
git clone https://github.com/0xMiden/tutorials.git
cd tutorials/examples/miden-bank
```

## Supplementary Guides

These standalone guides complement the tutorial:

- **[Testing with MockChain](https://docs.miden.xyz/builder/tutorials/rust-compiler/testing)** - Learn to test your contracts
- **[Debugging](https://docs.miden.xyz/builder/tutorials/rust-compiler/debugging)** - Troubleshoot common issues
- **[Common Pitfalls](https://docs.miden.xyz/builder/tutorials/rust-compiler/pitfalls)** - Avoid known gotchas

## Getting Help

If you get stuck during this tutorial:

- Check the [Miden Docs](https://docs.miden.xyz) for detailed technical references
- Join the [Build On Miden](https://t.me/BuildOnMiden) Telegram community for support
- Review the complete code in the [examples/miden-bank](https://github.com/0xMiden/tutorials/tree/main/examples/miden-bank) directory

Ready to build your first Miden banking application? Let's get started with [Part 0: Project Setup](./00-project-setup.md)!

//! Initialize Bank Account Binary
//!
//! This binary creates and initializes a bank account on the Miden network.
//! After initialization, the bank account ID is printed and can be used
//! with the deposit binary.
//!
//! # Usage
//! ```bash
//! cargo run --locked --bin initialize
//! ```
//!
//! # Output
//! Prints the bank account ID that should be used for subsequent deposits.

use integration::bank::{bank_package, script_package};
use integration::helpers::{
    build_tx_script_from_package, create_account_from_package, setup_client,
    wait_for_native_funding, wait_for_transaction, AccountCreationConfig, ClientSetup,
};

use anyhow::{Context, Result};
use miden_client::{account::StorageSlotName, transaction::TransactionRequestBuilder};

#[tokio::main]
async fn main() -> Result<()> {
    println!("=== Miden Bank Initialization ===\n");

    // Initialize client
    let ClientSetup {
        mut client,
        keystore,
    } = setup_client().await?;

    let sync_summary = client.sync_state().await?;
    println!(
        "Connected to network. Latest block: {}",
        sync_summary.block_num
    );

    // Build contracts
    println!("\nBuilding contracts...");
    let bank_package = bank_package()?;
    let init_tx_script_package = script_package("init-tx-script", &bank_package)?;

    let initialized_slot = StorageSlotName::new(integration::bank::INITIALIZED)?;
    let bank_cfg = AccountCreationConfig::default();
    let bank_account = create_account_from_package(&mut client, keystore, bank_package, bank_cfg)
        .await
        .context("Failed to create bank account")?;

    println!("  ✓ Bank account created");
    println!("  Bank Account ID: {}", bank_account.id().to_hex());

    wait_for_native_funding(&mut client, bank_account.id(), 0).await?;

    // Build and execute the initialization transaction
    println!("\nInitializing bank account...");

    let init_tx_script = build_tx_script_from_package(init_tx_script_package.as_ref())?;

    // Build transaction request with the init script
    // The script will call bank_account.initialize()
    let init_request = TransactionRequestBuilder::new()
        .custom_script(init_tx_script)
        .build()
        .context("Failed to build init transaction request")?;

    // Submit the initialization transaction from the bank account
    let init_tx_id = client
        .submit_new_transaction(bank_account.id(), init_request)
        .await
        .context("Failed to submit init transaction")?;

    println!("  ✓ Init transaction submitted: {}", init_tx_id.to_hex());

    wait_for_transaction(&mut client, init_tx_id).await?;
    let bank = client
        .get_account(bank_account.id())
        .await?
        .context("Bank missing after init")?;
    anyhow::ensure!(
        bank.storage().get_item(&initialized_slot)?[0].as_canonical_u64() == 1,
        "Bank did not initialize"
    );

    println!("\n=== Initialization Complete ===");
    println!("\nBank Account ID (use this for deposits):");
    println!("  {}", bank_account.id().to_hex());
    println!("\nTo make a deposit, run:");
    println!(
        "  cargo run --locked --bin deposit -- {}",
        bank_account.id().to_hex()
    );

    Ok(())
}

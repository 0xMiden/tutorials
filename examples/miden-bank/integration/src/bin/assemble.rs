//! Export the four packages for inspection. Tests and clients assemble in memory.

use std::path::PathBuf;

use anyhow::Result;
use integration::bank::{bank_package, script_package};

fn main() -> Result<()> {
    let out =
        PathBuf::from(std::env::var_os("CARGO_TARGET_DIR").unwrap_or_else(|| "target".into()))
            .join("miden");
    std::fs::create_dir_all(&out)?;
    let bank = bank_package()?;
    for package in [
        bank.clone(),
        script_package("deposit-note", &bank)?,
        script_package("init-tx-script", &bank)?,
        script_package("withdraw-request-note", &bank)?,
    ] {
        package.write_masp_file(&out)?;
        println!("{} ({})", package.name, package.kind);
    }
    Ok(())
}

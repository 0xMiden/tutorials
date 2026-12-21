//! Assemble a library target from source with the same packages as the transaction executor.

use std::{path::PathBuf, sync::Arc};

use anyhow::{anyhow, Context, Result};
use miden_assembly::{Assembler, DefaultSourceManager, ProjectTargetSelector};
use miden_package_registry::{InMemoryPackageRegistry, PackageCache};
use miden_protocol::{assembly::Package, transaction::TransactionKernel, CoreLibrary, ProtocolLib};
use miden_standards::StandardsLib;

// Cargo can reuse a binary from another checkout when the target directory is shared.
pub(crate) fn project_dir() -> PathBuf {
    let dir =
        std::env::var_os("CARGO_MANIFEST_DIR").unwrap_or_else(|| env!("CARGO_MANIFEST_DIR").into());
    PathBuf::from(dir).join("..")
}

pub fn assemble(name: &str, dependency: Option<Arc<Package>>) -> Result<Arc<Package>> {
    let manifest = project_dir()
        .join("contracts")
        .join(name)
        .join("miden-project.toml");

    let mut registry = InMemoryPackageRegistry::default();
    for package in [
        CoreLibrary::default().package(),
        TransactionKernel::package(),
        ProtocolLib::default().package(),
        StandardsLib::default().package(),
    ]
    .into_iter()
    .chain(dependency)
    {
        registry.cache_package(package)?;
    }

    Assembler::new(Arc::new(DefaultSourceManager::default()))
        .with_warnings_as_errors(true)
        .for_project_at_path(&manifest, &mut registry)
        .and_then(|mut project| project.assemble(ProjectTargetSelector::Library, "dev"))
        .map_err(|error| anyhow!("{error:?}"))
        .with_context(|| format!("assembling {}", manifest.display()))
}

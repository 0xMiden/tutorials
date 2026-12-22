use integration::{
    assembly::assemble,
    bank::{bank_package, script_package},
};
use miden_client::{
    account::AccountComponent, note::NoteScript, transaction::TransactionScript, Word,
};
use miden_package_registry::{InMemoryPackageRegistry, PackageCache, PackageProvider, Version};
use miden_protocol::{
    utils::serde::{Deserializable, Serializable},
    vm::{Package, TargetType},
};

#[test]
fn package_interfaces() -> anyhow::Result<()> {
    let bank = bank_package()?;
    let decoded = Package::read_from_bytes(&bank.to_bytes())?;
    assert_eq!(decoded.kind, TargetType::AccountComponent);
    assert_eq!(
        decoded
            .procedures_with_attribute("account_procedure")
            .count(),
        4
    );
    let account = AccountComponent::from_package(decoded, &Default::default())?;
    assert_eq!(account.storage_slots().len(), 2);
    assert_eq!(account.procedures().count(), 4);
    for proc in bank.procedures_with_attribute("account_procedure") {
        assert!(account
            .procedures()
            .any(|(root, auth)| !auth && Word::from(root) == proc.digest));
    }

    for name in ["deposit-note", "withdraw-request-note", "init-tx-script"] {
        let script = script_package(name, &bank)?;
        let decoded = Package::read_from_bytes(&script.to_bytes())?;
        assert!(decoded
            .manifest
            .dependencies()
            .any(|dep| dep == &bank.to_dependency()));
        let (kind, attribute, root) = if name == "init-tx-script" {
            (
                TargetType::TransactionScript,
                "transaction_script",
                Word::from(TransactionScript::from_package(&decoded)?.root()),
            )
        } else {
            (
                TargetType::Note,
                "note_script",
                Word::from(NoteScript::from_package(&decoded)?.root()),
            )
        };
        assert_eq!(decoded.kind, kind);
        // A verifier has the source tree, but no host-registered bank.
        let source = assemble(name, None)?;
        for package in [&decoded, source.as_ref()] {
            let mut exports = package.procedures_with_attribute(attribute);
            assert_eq!(exports.next().unwrap().digest, root);
            assert!(exports.next().is_none());
        }
    }
    Ok(())
}

#[test]
fn missing_bank_dependency() -> anyhow::Result<()> {
    let bank = bank_package()?;
    let note = script_package("deposit-note", &bank)?;
    // Look up the exact bank dependency recorded in the compiled note.
    let dep = note
        .manifest
        .dependencies()
        .find(|dep| dep.name == bank.name)
        .expect("deposit-note must depend on bank-account");
    let version = Version::new(dep.version.clone(), dep.digest);
    let mut registry = InMemoryPackageRegistry::default();
    let error = registry
        .load_package(&dep.name, &version)
        .expect_err("missing bank");
    assert!(error.to_string().contains("bank-account"), "{error}");
    registry.cache_package(bank)?;
    assert!(registry.load_package(&dep.name, &version).is_ok());
    Ok(())
}

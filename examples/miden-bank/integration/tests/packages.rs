use integration::{
    assembly::assemble,
    bank::{bank_package, script_package},
};
use miden_client::{
    account::AccountComponent, note::NoteScript, transaction::TransactionScript, Word,
};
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
        let mut exports = decoded.procedures_with_attribute(attribute);
        assert_eq!(exports.next().unwrap().digest, root);
        assert!(exports.next().is_none());
    }
    Ok(())
}

#[test]
fn missing_bank_dependency() {
    let error = assemble("deposit-note", None).expect_err("missing bank must stop assembly");
    assert!(format!("{error:#}").contains("bank-account"), "{error:#}");
}

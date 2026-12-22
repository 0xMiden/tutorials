---
sidebar_position: 5
title: "Part 5: Cross-Component Calls"
description: "Trace dynamic linking, inspect a note export and reproduce dependency, module and procedure lookup errors."
---

# Part 5: Cross-Component Calls

What connects `call.bank_account::deposit` to the account that actually holds the assets? Three names and a stack convention must line up. You'll test all of them without breaking the working deposit note.

## Step 1. Trace the dependency

| Location                      | Name           | Purpose                                      |
| ----------------------------- | -------------- | -------------------------------------------- |
| Account manifest, `[package]` | `bank-account` | Package name and version for the registry    |
| Account manifest, `[lib]`     | `bank_account` | Module namespace for `use bank_account`      |
| Account source                | `deposit`      | Public procedure marked `@account_procedure` |
| Note source                   | `main`         | Entry point marked `@note_script`            |

Review `integration/src/assembly.rs`. The host puts core, kernel, protocol and standards packages in a fresh registry. `bank_package()` assembles the component and adds the schema. `script_package("deposit-note", &bank)` then passes the same bank to `assemble`. The manifest also gives the assembler a path to the bank source for builds that start with just the standard packages.

The assembler resolves the procedure to its MAST root, the digest identifying the compiled procedure. The note can refer to that root without carrying a second copy of the account implementation. Reassemble dependent scripts when the bank changes. Reusing the same source name alone does not guarantee that the executing account exposes the root a note expects.

## Step 2. Check the stack boundary

`exec` runs a local helper or linked library procedure in the current context. Use `call` to enter the bank's account procedure in a fresh context. The caller supplies its arguments in stack order.

```text
                  top                                       bottom
deposit note      suffix prefix | asset ID | asset value | six zeros | remaining
account receives  suffix prefix | asset ID | asset value | six zeros
account returns   sixteen elements
deposit resumes   sixteen elements                                  | remaining
```

The count survives because the caller placed it underneath the 16-element frame. Swapping the two sender limbs still produces valid MASM. It fails the account's sender check when the note executes. An assembly test alone cannot check the data you supply at runtime.

## Step 3. Reproduce three linking errors

Add this test file. First, compare the entry point built with the registered bank to the one built from source. Then look up the compiled note's bank dependency in an empty registry. The lookup uses the version and digest recorded in the note. Register the bank and repeat the same lookup. The last test compiles throwaway snippets.

```rust title="integration/tests/links.rs"
use integration::{assembly::assemble, bank::{bank_package, script_package}};
use miden_client::{note::NoteScript, Word};
use miden_package_registry::{InMemoryPackageRegistry, PackageCache, PackageProvider, Version};
use miden_standards::code_builder::CodeBuilder;

#[test]
fn linked_note() -> anyhow::Result<()> {
    let bank = bank_package()?;
    let package = script_package("deposit-note", &bank)?;
    assert!(package.manifest.dependencies().any(|dep| dep == &bank.to_dependency()));
    let root = Word::from(NoteScript::from_package(&package)?.root());
    assert_eq!(package.get_procedure_root_by_path("deposit_note::main"), Some(root));
    let source = assemble("deposit-note", None)?;
    assert_eq!(Word::from(NoteScript::from_package(&source)?.root()), root);
    Ok(())
}

#[test]
fn missing_dependency() -> anyhow::Result<()> {
    let bank = bank_package()?;
    let note = script_package("deposit-note", &bank)?;
    let dep = note.manifest.dependencies()
        .find(|dep| dep.name == bank.name)
        .expect("deposit-note must depend on bank-account");
    let version = Version::new(dep.version.clone(), dep.digest);
    let mut registry = InMemoryPackageRegistry::default();
    let error = registry.load_package(&dep.name, &version).expect_err("missing bank");
    assert!(error.to_string().contains("bank-account"), "{error}");
    println!("{error}");
    registry.cache_package(bank)?;
    assert!(registry.load_package(&dep.name, &version).is_ok());
    Ok(())
}

#[test]
fn bad_calls() -> anyhow::Result<()> {
    let bank = bank_package()?;
    for (module, procedure) in [("missing_bank", "deposit"), ("bank_account", "missing_deposit")] {
        let code = format!(r#"
            use {module}
            @note_script
            pub proc main()
                call.{module}::{procedure}
            end
        "#);
        let error = CodeBuilder::new()
            .with_warnings_as_errors(true)
            .with_dynamically_linked_package(bank.as_ref())?
            .compile_note_script(code)
            .expect_err("unresolved call");
        let missing = if module == "missing_bank" { module } else { procedure };
        assert!(error.to_string().contains(&format!("undefined item '{missing}'")), "{error}");
        println!("{error}");
    }
    Ok(())
}
```

```bash
cargo test --locked -p integration --tests -- --nocapture
```

You should see **5 passing tests** across the integration test files. Two tests deliberately print diagnostics. Read the innermost diagnostic and use this checklist.

| Failing input                        | When it fails                              | Repair                                     |
| ------------------------------------ | ------------------------------------------ | ------------------------------------------ |
| No bank in the registry              | Resolving the compiled note's dependencies | Register the bank used to link the note    |
| `use missing_bank`                   | Resolving the imported module              | Match the library namespace `bank_account` |
| `call.bank_account::missing_deposit` | Resolving the exported procedure           | Use `deposit` and check the account export |

`linked_note` checks the bank dependency and confirms that the note loader selects the exported `main` digest. The next package will use the same bank dependency with a different entry-point attribute.

## Next Steps

Continue to [Part 6: Transaction Scripts](./06-transaction-scripts.md).

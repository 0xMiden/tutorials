//! The bank's package metadata and the host side of its storage formats.

use std::sync::Arc;

use anyhow::Result;
use miden_client::{
    account::{AccountId, StorageSlotName},
    asset::FungibleAsset,
    note::{NoteTag, NoteType, P2idNote},
    Felt, Word,
};
use miden_protocol::{
    account::component::{
        AccountComponentMetadata, SchemaType, StorageSchema, StorageSlotSchema, WordSchema,
    },
    utils::serde::Serializable,
    vm::{Package, Section, SectionId},
};

use crate::assembly::assemble;

pub const INITIALIZED: &str = "bank_account::bank::initialized";
pub const BALANCES: &str = "bank_account::bank::balances";

/// MASM declares slot identifiers. Add the schema before linking any dependents.
pub fn bank_package() -> Result<Arc<Package>> {
    let mut bank = assemble("bank-account", None)?;
    let schema = StorageSchema::new([
        (
            StorageSlotName::new(INITIALIZED)?,
            StorageSlotSchema::value(
                "Deposits and withdrawals enabled",
                WordSchema::new_simple_with_default(SchemaType::native_word(), Word::default()),
            ),
        ),
        (
            StorageSlotName::new(BALANCES)?,
            StorageSlotSchema::map(
                "Balance per depositor and asset",
                SchemaType::native_word(),
                SchemaType::native_word(),
            ),
        ),
    ])?;
    let metadata = AccountComponentMetadata::new("bank-account")
        .with_version(bank.version.clone())
        .with_storage_schema(schema);
    Arc::make_mut(&mut bank).sections.push(Section::new(
        SectionId::ACCOUNT_COMPONENT_METADATA,
        metadata.to_bytes(),
    ));
    Ok(bank)
}

pub fn script_package(name: &str, bank: &Arc<Package>) -> Result<Arc<Package>> {
    assemble(name, Some(Arc::clone(bank)))
}

/// Keep both the faucet prefix and its encoded suffix, including asset metadata.
pub fn balance_key(owner: AccountId, asset: FungibleAsset) -> Word {
    let id = asset.to_id_word();
    Word::from([owner.prefix().as_felt(), owner.suffix(), id[3], id[2]])
}

/// The request has no attached assets. Its note sender must be the depositor.
pub fn withdrawal_storage(
    owner: AccountId,
    asset: FungibleAsset,
    serial: Word,
    visibility: NoteType,
) -> Vec<Felt> {
    let id = asset.to_id_word();
    let mut storage = vec![Felt::from(asset.amount()), Felt::ZERO, id[2], id[3]];
    storage.extend_from_slice(serial.as_elements());
    storage.push(Felt::from(NoteTag::with_account_target(owner).as_u32()));
    storage.push(visibility.into());
    storage.extend_from_slice(Word::from(P2idNote::script_root()).as_elements());
    storage
}

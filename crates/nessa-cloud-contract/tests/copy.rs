use std::{collections::BTreeMap, fs, path::Path};

use serde_json::Value;
use sha2::{Digest, Sha256};

fn digest_of(version: &str, files: &BTreeMap<String, Vec<u8>>) -> String {
    let mut hash = Sha256::new();
    hash.update(format!("{version}\0"));
    for (name, bytes) in files {
        hash.update(format!("{name}\0{}\0", bytes.len()));
        hash.update(bytes);
    }
    format!("sha256:{}", hex::encode(hash.finalize()))
}

fn copied() -> (Value, BTreeMap<String, Vec<u8>>) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("generated");
    let mut files: BTreeMap<String, Vec<u8>> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap())
        .map(|entry| {
            (
                entry.file_name().into_string().unwrap(),
                fs::read(entry.path()).unwrap(),
            )
        })
        .collect();
    let contract = files.remove("contract.json").unwrap();
    (serde_json::from_slice(&contract).unwrap(), files)
}

#[test]
fn the_copy_is_what_nessa_pages_generated() {
    let (contract, files) = copied();
    assert_eq!(
        digest_of(contract["version"].as_str().unwrap(), &files),
        contract["digest"].as_str().unwrap(),
        "this copy was changed by hand: run pnpm copy in nessa-pages/contract",
    );
}

#[test]
fn a_changed_byte_changes_the_digest() {
    let (contract, mut files) = copied();
    files.get_mut("types.rs").unwrap().push(b' ');
    assert_ne!(
        digest_of(contract["version"].as_str().unwrap(), &files),
        contract["digest"].as_str().unwrap(),
    );
}

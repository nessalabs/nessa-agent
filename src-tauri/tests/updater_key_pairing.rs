use std::env::{self, VarError};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use minisign_verify::{PublicKey, Signature};

const REQUIRE_PAIRING: &str = "NESSA_REQUIRE_UPDATER_KEY_PAIRING";

const FIXTURE: &[u8] = b"nessa updater key pairing fixture\n";

const OTHER_PUBKEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEZERDNFRjIxMzgwMkQ5RjUKUldUMTJRSTRJZS9UL2ZtYjc0a1ZESmxhci9CL0l1dzV1REhrc3N4QXBHbnY0OGtnU29jcVVDZUsK";
const OTHER_SIGNATURE: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVUMTJRSTRJZS9UL1J3WDJCWWh6NXFtL2RzS1FqQVZ1Z2dGeWpQTXc2ZEk5dXdHSllVdDlPRXRnY0N1aUNRQWdhR0xlSWpiZ3ltcEJhS0FjM1NjRG5FZFp6RFFISEJTdWdBPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzg5Njk4NjU4CWZpbGU6cGF5bG9hZC5iaW4KUWVxMzZhaG1uODlyNkJrUHhWbGxYRitTU2twc0pCNGs2ay8yMVRKTmZOUGNmWlhRQm9ZQU4vT0ZDeWgzSWJMSlZ3ZjhyTEwrMDVyZzJoQnFHTjU1RFE9PQo=";

#[derive(Debug, Clone, PartialEq, Eq)]
enum Signing {
    Signed(String),
    Absent(String),
    Refused(String),
}

trait ReleaseSigner {
    fn sign(&self) -> Signing;
}

struct TauriSigner {
    root: PathBuf,
    scratch: PathBuf,
}

impl ReleaseSigner for TauriSigner {
    fn sign(&self) -> Signing {
        let (flag, key) =
            match (
                optional_var("TAURI_SIGNING_PRIVATE_KEY_PATH"),
                optional_var("TAURI_SIGNING_PRIVATE_KEY"),
            ) {
                (Some(path), _) => ("--private-key-path", path),
                (None, Some(key)) => ("--private-key", key),
                (None, None) => return Signing::Absent(
                    "neither TAURI_SIGNING_PRIVATE_KEY_PATH nor TAURI_SIGNING_PRIVATE_KEY is set"
                        .to_string(),
                ),
            };

        let payload = self.scratch.join("updater-key-pairing.bin");
        let produced = payload.with_extension("bin.sig");
        let _ = fs::remove_file(&produced);
        if let Err(error) =
            fs::create_dir_all(&self.scratch).and_then(|()| fs::write(&payload, FIXTURE))
        {
            return Signing::Refused(format!("could not stage the fixture: {error}"));
        }

        let pnpm = if cfg!(windows) { "pnpm.cmd" } else { "pnpm" };
        let run = Command::new(pnpm)
            .current_dir(&self.root)
            .args(["exec", "tauri", "signer", "sign", flag, &key])
            .args([
                "--password",
                &optional_var("TAURI_SIGNING_PRIVATE_KEY_PASSWORD").unwrap_or_default(),
            ])
            .arg(&payload)
            .output();

        let run = match run {
            Ok(run) => run,
            Err(error) => {
                return Signing::Refused(format!("could not run `{pnpm} exec tauri`: {error}"))
            }
        };
        if !run.status.success() {
            return Signing::Refused(format!(
                "`tauri signer sign` failed: {}",
                String::from_utf8_lossy(&run.stderr).trim()
            ));
        }

        match fs::read_to_string(&produced) {
            Ok(signature) => Signing::Signed(signature),
            Err(error) => Signing::Refused(format!(
                "`tauri signer sign` reported success but wrote no signature to {}: {error}",
                produced.display()
            )),
        }
    }
}

struct FixedSigning(Signing);

impl ReleaseSigner for FixedSigning {
    fn sign(&self) -> Signing {
        self.0.clone()
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Pairing {
    Paired,
    Mismatched(String),
    Unverified(String),
    Unusable(String),
}

fn pairing(configured_pubkey: &str, payload: &[u8], signing: &Signing) -> Pairing {
    let signature = match signing {
        Signing::Signed(signature) => signature,
        Signing::Absent(why) => {
            return Pairing::Unverified(format!("no release private key to sign with: {why}"))
        }
        Signing::Refused(why) => {
            return Pairing::Unusable(format!(
                "the release key did not produce a signature: {why}"
            ))
        }
    };

    let key = match decode_as_the_runtime_does(configured_pubkey)
        .as_deref()
        .map(PublicKey::decode)
    {
        Some(Ok(key)) => key,
        Some(Err(error)) => {
            return Pairing::Mismatched(format!(
                "the configured pubkey is not a minisign public key: {error}"
            ))
        }
        None => return Pairing::Mismatched("the configured pubkey is not base64".to_string()),
    };
    let signature = match decode_signature_file(signature)
        .as_deref()
        .map(Signature::decode)
    {
        Some(Ok(signature)) => signature,
        Some(Err(error)) => {
            return Pairing::Mismatched(format!(
                "the signature is not a minisign signature: {error}"
            ))
        }
        None => return Pairing::Mismatched("the signature is not base64".to_string()),
    };

    match key.verify(payload, &signature, true) {
        Ok(()) => Pairing::Paired,
        Err(error) => Pairing::Mismatched(error.to_string()),
    }
}

fn decode_as_the_runtime_does(encoded: &str) -> Option<String> {
    let decoded = STANDARD.decode(encoded).ok()?;
    String::from_utf8(decoded).ok()
}

fn decode_signature_file(encoded: &str) -> Option<String> {
    decode_as_the_runtime_does(encoded.trim())
}

fn optional_var(name: &str) -> Option<String> {
    match env::var(name) {
        Ok(value) if !value.trim().is_empty() => Some(value),
        Ok(_) | Err(VarError::NotPresent) | Err(VarError::NotUnicode(_)) => None,
    }
}

fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("src-tauri has a parent directory")
        .to_path_buf()
}

fn configured_pubkey() -> String {
    let config = repository_root().join("src-tauri/tauri.conf.json");
    let text = fs::read_to_string(&config)
        .unwrap_or_else(|error| panic!("read {}: {error}", config.display()));
    let parsed: serde_json::Value = serde_json::from_str(&text)
        .unwrap_or_else(|error| panic!("parse {}: {error}", config.display()));
    parsed["plugins"]["updater"]["pubkey"]
        .as_str()
        .expect("plugins.updater.pubkey is a string")
        .to_string()
}

#[test]
fn the_shipped_public_key_verifies_a_signature_from_the_release_private_key() {
    let signer = TauriSigner {
        root: repository_root(),
        scratch: PathBuf::from(env!("CARGO_TARGET_TMPDIR")),
    };

    match pairing(&configured_pubkey(), FIXTURE, &signer.sign()) {
        Pairing::Paired => {}
        Pairing::Mismatched(why) => panic!(
            "\n\
             UPDATER KEY PAIR MISMATCH\n\
             The `plugins.updater.pubkey` in src-tauri/tauri.conf.json is not the public half\n\
             of the key this machine signs with: {why}\n\
             Shipping this build would make every update it ever sees fail to verify, with no\n\
             way to repair it except a manual reinstall. Fix the key before releasing.\n"
        ),
        Pairing::Unusable(why) => panic!(
            "\n\
             UPDATER SIGNING KEY NAMED BUT UNUSABLE\n\
             {why}\n\
             A key was configured, so somebody meant this to be checked, and the check could\n\
             not run: a wrong path, a signer that is not there, a password that does not\n\
             open the key. This is a failure and not a skip — passing here would report a\n\
             broken signing setup as a verified one.\n"
        ),
        Pairing::Unverified(why) => {
            assert!(
                optional_var(REQUIRE_PAIRING).is_none(),
                "\n\
                 UPDATER KEY PAIRING NOT VERIFIED, and {REQUIRE_PAIRING} demands it.\n\
                 {why}\n\
                 A release must not be built without proving the shipped public key matches\n\
                 the signing key. Provide TAURI_SIGNING_PRIVATE_KEY_PATH or\n\
                 TAURI_SIGNING_PRIVATE_KEY.\n"
            );
            eprintln!(
                "\n\
                 ==================================================================\n\
                 SKIPPED, NOT PASSED: the updater key pair was NOT verified.\n\
                 {why}\n\
                 Nothing here checked that `plugins.updater.pubkey` in\n\
                 src-tauri/tauri.conf.json is the public half of the release signing key.\n\
                 If it is not, every shipped build rejects every update permanently.\n\
                 To verify, re-run with TAURI_SIGNING_PRIVATE_KEY_PATH set; see the header\n\
                 of src-tauri/tests/updater_key_pairing.rs.\n\
                 =================================================================="
            );
        }
    }
}

#[test]
fn a_signature_from_another_keypair_is_a_mismatch() {
    let signed = FixedSigning(Signing::Signed(OTHER_SIGNATURE.to_string())).sign();

    assert!(
        matches!(
            pairing(&configured_pubkey(), FIXTURE, &signed),
            Pairing::Mismatched(_)
        ),
        "the shipped key must reject a signature it did not make"
    );
}

#[test]
fn the_matching_public_key_accepts_that_same_signature() {
    let signed = FixedSigning(Signing::Signed(OTHER_SIGNATURE.to_string())).sign();

    assert_eq!(pairing(OTHER_PUBKEY, FIXTURE, &signed), Pairing::Paired);
}

#[test]
fn signing_other_bytes_is_a_mismatch() {
    let signed = FixedSigning(Signing::Signed(OTHER_SIGNATURE.to_string())).sign();

    assert!(matches!(
        pairing(OTHER_PUBKEY, b"different bytes\n", &signed),
        Pairing::Mismatched(_)
    ));
}

#[test]
fn an_unreachable_key_is_never_a_pass() {
    for signing in [
        Signing::Absent("no key on this machine".to_string()),
        Signing::Refused("`tauri signer sign` failed: bad password".to_string()),
    ] {
        assert_ne!(
            pairing(&configured_pubkey(), FIXTURE, &signing),
            Pairing::Paired
        );
    }
}

#[test]
fn no_key_here_is_a_skip_and_a_key_that_will_not_sign_is_a_failure() {
    assert!(matches!(
        pairing(
            &configured_pubkey(),
            FIXTURE,
            &Signing::Absent("no key on this machine".to_string())
        ),
        Pairing::Unverified(_)
    ));

    for why in [
        "`tauri signer sign` failed: bad password",
        "no such file or directory: /nowhere/release.key",
        "failed to run `pnpm`: command not found",
    ] {
        assert!(matches!(
            pairing(
                &configured_pubkey(),
                FIXTURE,
                &Signing::Refused(why.to_string())
            ),
            Pairing::Unusable(_)
        ));
    }
}

#[test]
fn a_public_key_that_is_not_one_is_a_mismatch_not_a_skip() {
    let signed = FixedSigning(Signing::Signed(OTHER_SIGNATURE.to_string())).sign();

    for configured in ["not base64 at all!!", "", OTHER_SIGNATURE] {
        assert!(
            matches!(
                pairing(configured, FIXTURE, &signed),
                Pairing::Mismatched(_)
            ),
            "{configured} must not verify"
        );
    }
}

#[test]
fn a_configured_key_the_runtime_cannot_read_is_a_mismatch_here_too() {
    let signed = FixedSigning(Signing::Signed(OTHER_SIGNATURE.to_string())).sign();

    for trailing in ["\n", " ", "\r\n", "\t"] {
        let padded = format!("{OTHER_PUBKEY}{trailing}");
        assert!(
            matches!(pairing(&padded, FIXTURE, &signed), Pairing::Mismatched(_)),
            "a key with {trailing:?} after it passed the gate; the runtime would refuse it",
        );
    }

    assert_eq!(pairing(OTHER_PUBKEY, FIXTURE, &signed), Pairing::Paired);
}

#[test]
fn a_signature_file_may_end_in_a_newline() {
    let signed = FixedSigning(Signing::Signed(format!("{OTHER_SIGNATURE}\n"))).sign();

    assert_eq!(pairing(OTHER_PUBKEY, FIXTURE, &signed), Pairing::Paired);
}

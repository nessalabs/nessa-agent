use std::sync::Arc;

use nessa_model_egress::application::contract_tests::token::{verifier_suite, DEPLOYMENT};
use nessa_model_egress::application::{TokenMint, TokenVerifier};
use nessa_model_egress::infrastructure::signer::{Ed25519Check, Ed25519Signer, SignerFiles};

#[test]
fn ed25519_tokens_hold_the_contract() {
    let (signer, _) = Ed25519Signer::generate().unwrap();
    let (other, _) = Ed25519Signer::generate().unwrap();
    let check = Ed25519Check::new(signer.public_key());
    verifier_suite(
        Arc::new(TokenMint::new(Arc::new(signer))),
        Arc::new(TokenMint::new(Arc::new(other))),
        Arc::new(TokenVerifier::new(Arc::new(check), DEPLOYMENT)),
    );
}

#[test]
fn the_signer_files_keep_one_key_and_publish_its_public_half() {
    let directory = tempfile::tempdir().unwrap();
    let files = SignerFiles::in_directory(directory.path());
    let first = files.signer().unwrap().public_key();
    let again = files.signer().unwrap().public_key();
    assert_eq!(first, again);
    let check = files.check().unwrap();
    let signer = files.signer().unwrap();
    use nessa_model_egress::application::{SignatureCheck, TokenSigner};
    assert!(check.verify(b"m", &signer.sign(b"m").unwrap()));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(directory.path().join("turn-signer.pk8"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o077, 0);
    }
}

#[test]
fn processes_starting_together_agree_on_one_signer_and_a_damaged_key_is_never_replaced() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().to_path_buf();
    let keys: Vec<Vec<u8>> = (0..8)
        .map(|_| {
            let path = path.clone();
            std::thread::spawn(move || {
                SignerFiles::in_directory(&path)
                    .signer()
                    .unwrap()
                    .public_key()
            })
        })
        .collect::<Vec<_>>()
        .into_iter()
        .map(|handle| handle.join().unwrap())
        .collect();
    assert!(keys.windows(2).all(|pair| pair[0] == pair[1]));
    use nessa_model_egress::application::{SignatureCheck, TokenSigner};
    let files = SignerFiles::in_directory(&path);
    let signer = files.signer().unwrap();
    assert!(files
        .check()
        .unwrap()
        .verify(b"m", &signer.sign(b"m").unwrap()));
    let leftovers = std::fs::read_dir(&path)
        .unwrap()
        .filter(|entry| {
            entry
                .as_ref()
                .unwrap()
                .file_name()
                .to_string_lossy()
                .contains("staged")
        })
        .count();
    assert_eq!(leftovers, 0);
    std::fs::write(path.join("turn-signer.pk8"), b"damaged").unwrap();
    assert!(files.signer().is_err());
    assert_eq!(
        std::fs::read(path.join("turn-signer.pk8")).unwrap(),
        b"damaged"
    );
}

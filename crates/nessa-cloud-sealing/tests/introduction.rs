use nessa_cloud_sealing::{
    introduction_statement, sign_as_device, signed_by, signing_half, IntroductionStatement,
    SigningSecret,
};
use zeroize::Zeroizing;

#[test]
fn spec_ndev_064_the_statement_binds_each_of_its_parts() {
    let message = IntroductionStatement {
        native_key: &[1; 32],
        pairing_key: &[2; 32],
        attempt: &[3; 16],
        issued_at_ms: 4,
        account: "ab",
        device: "c",
        sign_in: "d",
        name: "iPhone",
        platform: "ios",
    };
    let others = [
        IntroductionStatement {
            native_key: &[9; 32],
            ..message
        },
        IntroductionStatement {
            pairing_key: &[9; 32],
            ..message
        },
        IntroductionStatement {
            attempt: &[9; 16],
            ..message
        },
        IntroductionStatement {
            issued_at_ms: 5,
            ..message
        },
        IntroductionStatement {
            account: "a",
            device: "bc",
            ..message
        },
        IntroductionStatement {
            device: "cd",
            sign_in: "",
            ..message
        },
        IntroductionStatement {
            sign_in: "e",
            ..message
        },
        IntroductionStatement {
            name: "iPhone 2",
            ..message
        },
        IntroductionStatement {
            platform: "ipados",
            ..message
        },
    ];
    let phone = SigningSecret::from_bytes(Zeroizing::new([7; 32]));
    let signature = sign_as_device(&phone, &introduction_statement(message));
    let says = |one| {
        signed_by(
            &signing_half(&phone),
            &introduction_statement(one),
            &signature,
        )
    };
    assert!(says(message));
    for other in others {
        assert!(!says(other), "{other:?}");
    }
}

#[test]
fn spec_ndev_064_the_statements_bytes_stay_the_same() {
    let message = IntroductionStatement {
        native_key: &[1; 32],
        pairing_key: &[2; 32],
        attempt: &[3; 16],
        issued_at_ms: 4,
        account: "ab",
        device: "c",
        sign_in: "d",
        name: "iPhone",
        platform: "ios",
    };
    let hex: String = introduction_statement(message)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(
        hex,
        concat!(
            "000000000000001c6e657373612d6465766963652d696e74726f64756374696f6e2f7631",
            "00000000000000026162",
            "000000000000000163",
            "000000000000000164",
            "00000000000000200101010101010101010101010101010101010101010101010101010101010101",
            "00000000000000200202020202020202020202020202020202020202020202020202020202020202",
            "000000000000001003030303030303030303030303030303",
            "000000000000000134",
            "00000000000000066950686f6e65",
            "0000000000000003696f73"
        )
    );
}

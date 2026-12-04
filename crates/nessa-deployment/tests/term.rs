use nessa_deployment::{Epoch, IdentityError, LeaseTerm, StoreIncarnation};

const TEXT: &str = "0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0";

#[test]
fn an_incarnation_reads_and_prints_its_canonical_uuid() {
    let incarnation = StoreIncarnation::parse(TEXT).unwrap();
    assert_eq!(incarnation.to_string(), TEXT);
    assert_eq!(
        StoreIncarnation::from_bytes(*incarnation.as_bytes()),
        incarnation
    );
    assert_eq!(incarnation.as_bytes()[0], 0x0f);
    assert_eq!(incarnation.as_bytes()[15], 0xf0);
}

#[test]
fn an_instance_name_uses_the_first_eight_digits() {
    assert_eq!(StoreIncarnation::parse(TEXT).unwrap().prefix8(), "0f1e2d3c");
}

#[test]
fn an_incarnation_is_only_lowercase_hyphenated_hex() {
    for refused in [
        "",
        "0F1E2D3C-4B5A-6978-8796-A5B4C3D2E1F0",
        "0f1e2d3c4b5a69788796a5b4c3d2e1f0",
        "0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f",
        "0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f00",
        "0f1e2d3c-4b5a-6978-8796a-5b4c3d2e1f0",
        "0f1e2d3g-4b5a-6978-8796-a5b4c3d2e1f0",
        "{0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0}",
    ] {
        assert_eq!(
            StoreIncarnation::parse(refused),
            Err(IdentityError::NotAnIncarnation),
            "{refused:?}"
        );
    }
}

#[test]
fn a_term_differs_when_either_part_differs() {
    let first = StoreIncarnation::from_bytes([1; 16]);
    let second = StoreIncarnation::from_bytes([2; 16]);
    let term = LeaseTerm {
        store: first,
        epoch: Epoch::FIRST,
    };
    assert_ne!(
        term,
        LeaseTerm {
            store: second,
            epoch: Epoch::FIRST
        }
    );
    assert_ne!(
        term,
        LeaseTerm {
            store: first,
            epoch: Epoch::FIRST.next().unwrap()
        }
    );
}

#[test]
fn a_bad_incarnation_says_what_was_wrong() {
    assert_eq!(
        IdentityError::NotAnIncarnation.to_string(),
        "store incarnation must be a lowercase hyphenated UUID"
    );
}

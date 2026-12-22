use crate::{read_record, Offered, Reading, Seen};

#[kani::proof]
fn proof_acctkey_006_a_device_never_goes_back() {
    let seen = Seen {
        version: kani::any(),
        revision: kani::any(),
    };
    let offered = Offered {
        version: kani::any(),
        revision: kani::any(),
        same_public_key: kani::any(),
        same_record: kani::any(),
    };
    let reading = read_record(seen, offered);
    kani::cover!(reading == Reading::Same);
    kani::cover!(reading == Reading::Newer);
    kani::cover!(reading == Reading::FollowTheChain);
    kani::cover!(reading == Reading::Older);
    kani::cover!(reading == Reading::Refused);
    match reading {
        Reading::Same => assert!(
            offered.version == seen.version
                && offered.revision == seen.revision
                && offered.same_public_key
                && offered.same_record
        ),
        Reading::Newer => assert!(
            offered.version == seen.version
                && offered.revision > seen.revision
                && offered.same_public_key
        ),
        Reading::FollowTheChain => {
            assert!(offered.version > seen.version && offered.revision > seen.revision);
        }
        Reading::Older => {
            assert!(offered.version < seen.version || offered.revision < seen.revision);
        }
        Reading::Refused => assert!(
            (offered.version == seen.version && !offered.same_public_key)
                || (offered.version == seen.version
                    && offered.revision == seen.revision
                    && !offered.same_record)
                || (offered.version > seen.version && offered.revision == seen.revision)
        ),
    }
}

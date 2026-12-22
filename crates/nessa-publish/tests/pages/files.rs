use nessa_cloud_contract::{KeyRef, PrivateIndex, ReleaseContent};
use nessa_cloud_sealing::{ArtifactSecret, Entropy, SealingProblem};
use nessa_publish::application::{open_part, private_version, Part};
use nessa_publish_core::content::File;
use zeroize::Zeroizing;

struct Counting;

impl Entropy for Counting {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), SealingProblem> {
        bytes.fill(7);
        Ok(())
    }
}

#[test]
fn opens_only_the_part_it_locked() {
    let secret = ArtifactSecret::from_bytes(Zeroizing::new([9; 32]));
    let key = KeyRef {
        key: "key_1".into(),
        version: 1,
    };
    let files = [File {
        path: "index.md".into(),
        media_type: "text/markdown".into(),
        bytes: b"# Plan".to_vec(),
    }];
    let version = private_version(&Counting, "page_1", &key, &secret, &files).unwrap();
    let ReleaseContent::Private { index, .. } = &version.content else {
        panic!("not private");
    };
    let open = |page, part, digest: &str| {
        let plain = open_part(page, &key, &secret, part, &version.bytes[digest]);
        plain.map(|plain| plain.to_vec())
    };
    let listed = open("page_1", Part::Index, index).unwrap();
    let listed: PrivateIndex = serde_json::from_slice(&listed).unwrap();
    let file = &listed.files[0].digest;
    let named = |path| Part::File { path };
    assert_eq!(
        open("page_1", named("index.md"), file).unwrap(),
        b"# Plan".to_vec()
    );
    assert!(open("page_2", named("index.md"), file).is_err());
    assert!(open("page_1", named("other.md"), file).is_err());
    assert!(open("page_1", Part::Index, file).is_err());
    assert!(open("page_1", named("index.md"), index).is_err());
}

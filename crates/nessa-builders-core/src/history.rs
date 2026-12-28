#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Known<D> {
    pub digest: D,
    pub taken: bool,
}

pub fn has_release<D: PartialEq>(
    newest_first: impl IntoIterator<Item = D>,
    release: Option<&D>,
    known: &[Known<D>],
) -> bool {
    let Some(release) = release else {
        return false;
    };
    for version in newest_first {
        if version == *release {
            return true;
        }
        if known.iter().any(|one| one.taken && one.digest == version) {
            return false;
        }
    }
    false
}

use crate::mine::Seen;
use std::path::Path;

pub(crate) fn seen(_: &Path) -> Option<Seen> {
    None
}

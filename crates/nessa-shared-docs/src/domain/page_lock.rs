use super::{is_link_key, key_for_room};
use nessa_cloud_contract::Mode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageLock {
    Open,
    RoomKey,
    LinkKey,
}

impl PageLock {
    #[must_use]
    pub const fn mode(self) -> Mode {
        match self {
            Self::Open => Mode::Public,
            Self::RoomKey | Self::LinkKey => Mode::Private,
        }
    }

    #[must_use]
    pub fn takes(self, page: &str, room: &str, key: &str) -> bool {
        match self {
            Self::Open => false,
            Self::RoomKey => key == key_for_room(room),
            Self::LinkKey => is_link_key(page, key),
        }
    }
}

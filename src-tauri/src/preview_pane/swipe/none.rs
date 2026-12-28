use std::rc::Weak;

use super::{Browser, Shared};

pub(super) struct Place;

impl Place {
    pub(super) fn of(_: &Browser) -> Self {
        Self
    }
}

pub(super) struct Trackpad;

impl Trackpad {
    pub(super) fn listen(_: Weak<Shared>) -> Self {
        Self
    }
}

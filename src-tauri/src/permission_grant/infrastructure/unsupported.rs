use crate::permission_grant::application::{
    DragFailure, DragListener, FoundWindow, GrantStatus, GuideDrag, PermissionProbe, Pointer,
    Prompted, SettingsFailure, SystemRecords, SystemSettings,
};
use nessa_permission_grant_core::{DragPicture, Holder, Permission, Rect};

pub(crate) struct NoProbe;

impl PermissionProbe for NoProbe {
    fn status(&self, _: Permission) -> GrantStatus {
        GrantStatus::NotApplicable
    }
}

pub(crate) struct NoSettings;

impl SystemSettings for NoSettings {
    fn open(&self, _: Permission) -> Result<(), SettingsFailure> {
        Err(SettingsFailure::NotApplicable)
    }

    fn quit(&self) {}

    fn window(&self) -> Option<FoundWindow> {
        None
    }

    fn frame(&self, _: u32) -> Option<Rect> {
        None
    }

    fn home_screen(&self) -> Rect {
        Rect::new(0.0, 0.0, 0.0, 0.0)
    }
}

pub(crate) struct NoPointer;

impl Pointer for NoPointer {
    fn is_pressed(&self) -> bool {
        false
    }
}

pub(crate) struct NoRecords;

impl SystemRecords for NoRecords {
    fn forget(&self, _: Permission) {}

    fn prompt(&self, _: Permission) -> Prompted {
        Prompted::NotAsked
    }
}

pub(crate) struct NoDrag;

impl GuideDrag for NoDrag {
    fn start(
        &self,
        _: Holder,
        _: Box<dyn DragListener>,
        _: Option<&DragPicture>,
    ) -> Result<(), DragFailure> {
        Err(DragFailure::NotApplicable)
    }
}

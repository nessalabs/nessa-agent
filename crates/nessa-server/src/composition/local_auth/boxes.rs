use super::setup_error;
use crate::{
    core::RunError,
    workspaces::infrastructure::{BoatApp, LocalBoxHost, TestBoxes},
};
use std::{io, path::PathBuf};

pub(super) fn child_program() -> io::Result<PathBuf> {
    std::env::current_exe()
}

pub(super) fn cloud_box_host() -> Option<LocalBoxHost> {
    if !cfg!(debug_assertions) {
        return None;
    }
    std::env::var_os("NESSA_CLOUD_BOX_HOST").map(|root| LocalBoxHost::new(root.into()))
}

pub(super) fn test_boxes() -> Result<Option<TestBoxes>, RunError> {
    let at = std::env::var_os("NESSA_TEST_BOXES");
    TestBoxes::of(cfg!(debug_assertions), at.as_deref())
        .map_err(|error| setup_error(format!("NESSA_TEST_BOXES can't be read: {error}")))
}

pub(super) fn boat_app() -> BoatApp {
    let Some(path) = std::env::var_os("NESSA_BOAT_APP") else {
        return BoatApp::released();
    };
    match std::fs::read(&path).map(|bytes| BoatApp::parse(&bytes)) {
        Ok(Ok(app)) => app,
        Ok(Err(problem)) => {
            tracing::error!(
                ?problem,
                "NESSA_BOAT_APP does not describe a Boat app; using the released one"
            );
            BoatApp::released()
        }
        Err(error) => {
            tracing::error!(%error, "NESSA_BOAT_APP could not be read; using the released one");
            BoatApp::released()
        }
    }
}

use std::{
    hash::{DefaultHasher, Hash, Hasher},
    io,
    path::PathBuf,
    sync::Arc,
    time::Duration,
};

use nessa_local_storage::create_directory;
use nessa_simulators::application::SimulatorError;

use crate::Xcrun;

const SOURCE: &str = include_str!("hand.m");
const BUILD_TIME: Duration = Duration::from_secs(30);
const ARCHITECTURE: &str = if cfg!(target_arch = "aarch64") {
    "arm64"
} else {
    "x86_64"
};
const HOW: [&str; 9] = [
    "--sdk",
    "iphonesimulator",
    "clang",
    "-arch",
    ARCHITECTURE,
    "-mios-simulator-version-min=15.0",
    "-fobjc-arc",
    "-framework",
    "Foundation",
];

fn name() -> String {
    let mut from = DefaultHasher::new();
    (SOURCE, HOW).hash(&mut from);
    format!("hand-{:016x}", from.finish())
}

pub struct OwnHand {
    pub xcrun: Arc<Xcrun>,
    pub folder: PathBuf,
}

impl OwnHand {
    pub(crate) async fn program(&self) -> Option<PathBuf> {
        self.built()
            .await
            .inspect_err(|error| {
                tracing::warn!(
                    ?error,
                    "the program that touches a simulator from inside was not built"
                );
            })
            .ok()
    }

    async fn built(&self) -> Result<PathBuf, SimulatorError> {
        let failed = |error: io::Error| SimulatorError::failed(error.to_string());
        create_directory(&self.folder).map_err(failed)?;
        let program = self.folder.join(name());
        if program.is_file() {
            return Ok(program);
        }
        let building = tempfile::tempdir_in(&self.folder).map_err(failed)?;
        let (from, into) = (building.path().join("hand.m"), building.path().join("hand"));
        std::fs::write(&from, SOURCE).map_err(failed)?;
        let paths = ["-o", &*into.to_string_lossy(), &*from.to_string_lossy()].map(str::to_owned);
        let asked: Vec<&str> = HOW
            .into_iter()
            .chain(paths.iter().map(String::as_str))
            .collect();
        self.xcrun.run(&asked, BUILD_TIME).await?.well()?;
        std::fs::rename(&into, &program).map_err(failed)?;
        Ok(program)
    }
}

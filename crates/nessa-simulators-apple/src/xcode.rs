use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    sync::Arc,
};

use nessa_simulators::domain::Missing;

use crate::ProgramEnv;

const DEVELOPER_DIR: &str = "DEVELOPER_DIR";
const SIMCTL: &str = "usr/bin/simctl";
const ON_A_MAC: [&str; 3] = [
    "/var/db/xcode_select_link",
    "/Applications/Xcode.app/Contents/Developer",
    "/Applications/Xcode-beta.app/Contents/Developer",
];
const NEEDS_MACOS: [u32; 2] = [26, 6];

pub struct Xcode {
    pub env: ProgramEnv,
    pub folders: Vec<PathBuf>,
    pub system_version: PathBuf,
    pub has_apple_silicon: bool,
}

impl Xcode {
    pub fn on_this_mac(env: ProgramEnv, instead: Option<PathBuf>) -> Arc<Self> {
        Arc::new(Self {
            env,
            folders: instead
                .map_or_else(|| ON_A_MAC.map(PathBuf::from).to_vec(), |only| vec![only]),
            system_version: "/System/Library/CoreServices/SystemVersion.plist".into(),
            has_apple_silicon: cfg!(target_arch = "aarch64"),
        })
    }

    fn found(&self, env: &[(OsString, OsString)]) -> Option<PathBuf> {
        let named = env.iter().rfind(|(name, _)| name == DEVELOPER_DIR);
        named
            .map(|(_, folder)| Path::new(folder))
            .into_iter()
            .chain(self.folders.iter().map(PathBuf::as_path))
            .find(|folder| folder.join(SIMCTL).is_file())
            .and_then(|folder| folder.canonicalize().ok())
    }

    pub fn program_env(self: &Arc<Self>) -> ProgramEnv {
        let xcode = self.clone();
        Arc::new(move || {
            let xcode = xcode.clone();
            Box::pin(async move {
                xcode
                    .with_developer_folder()
                    .await
                    .unwrap_or_else(|(env, _)| env)
            })
        })
    }

    pub(crate) async fn env(&self) -> Result<Vec<(OsString, OsString)>, Missing> {
        self.with_developer_folder()
            .await
            .map_err(|(_, missing)| missing)
    }

    async fn with_developer_folder(
        &self,
    ) -> Result<Vec<(OsString, OsString)>, (Vec<(OsString, OsString)>, Missing)> {
        let mut env = (self.env)().await;
        let Some(folder) = self.found(&env) else {
            return Err((env, self.instead()));
        };
        env.retain(|(name, _)| name != DEVELOPER_DIR);
        env.push((DEVELOPER_DIR.into(), folder.into()));
        Ok(env)
    }

    pub(crate) fn instead(&self) -> Missing {
        if !self.has_apple_silicon {
            return Missing::Silicon;
        }
        let version = std::fs::read_to_string(&self.system_version);
        match version.ok().as_deref().and_then(product_version) {
            Some(version) if version.as_slice() < NEEDS_MACOS.as_slice() => Missing::Macos,
            _ => Missing::Xcode,
        }
    }
}

fn product_version(plist: &str) -> Option<Vec<u32>> {
    let (_, after) = plist.split_once("<key>ProductVersion</key>")?;
    let (_, value) = after.split_once("<string>")?;
    let (version, _) = value.split_once("</string>")?;
    version.split('.').map(|part| part.parse().ok()).collect()
}

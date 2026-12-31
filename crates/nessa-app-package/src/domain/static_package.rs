use std::collections::{BTreeMap, BTreeSet};

use nessa_apps_core::source::AppSource;
use nessa_types::app_identity::{ExtensionAppId, ExtensionAppIdError};
use nessa_types::app_rights::PluginRight;

use super::asset_integrity::{verify_asset, AssetIntegrityError};
use super::command::{validate_commands, AppCommand, CommandDeclaration};
use super::desktop::DesktopRequest;
use super::lent_tool::{validate_tools_everywhere, LentTool, ToolDeclaration};
use super::view::{validate_views, AppView, ViewDeclaration, ViewPlace};

pub const MAX_MANIFEST_BYTES: usize = 64 * 1024;
pub const MAX_FILES: usize = 128;
pub const MAX_PATH_BYTES: usize = 240;
const MAX_COMPONENT_BYTES: usize = 64;
const MAX_COMPONENTS: usize = 8;

#[derive(Debug, Eq, PartialEq)]
pub enum PackageError {
    ManifestTooLarge,
    MalformedManifest,
    UnsupportedVersion(u32),
    InvalidAppId(ExtensionAppIdError),
    InvalidPackageVersion,
    InvalidRequestedCapabilities,
    TooManyFiles,
    InvalidPath,
    ConflictingPaths,
    InvalidEntrypoint,
    InvalidIcon,
    InvalidServer,
    InvalidDesktopRequests,
    InvalidViews,
    InvalidTools,
    InvalidCommands,
    InvalidSource,
    InvalidDigest,
    MissingAsset,
    UndeclaredAsset,
    AssetIntegrity(AssetIntegrityError),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ServerRuntime {
    Node,
    Bun,
}

impl ServerRuntime {
    pub(crate) fn from_declaration(value: &str) -> Option<Self> {
        match value {
            "node" => Some(Self::Node),
            "bun" => Some(Self::Bun),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Node => "node",
            Self::Bun => "bun",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppServer {
    entry: String,
    runtime: ServerRuntime,
}

impl AppServer {
    pub fn entry(&self) -> &str {
        &self.entry
    }

    pub fn runtime(&self) -> ServerRuntime {
        self.runtime
    }
}

pub(crate) struct AssetDeclaration {
    pub path: String,
    pub size_bytes: u64,
    pub sha256: [u8; 32],
}

#[derive(Debug)]
pub struct PackageManifest {
    app_id: ExtensionAppId,
    package_version: String,
    entrypoint: String,
    icon: Option<String>,
    server: Option<AppServer>,
    requested_capabilities: BTreeSet<PluginRight>,
    desktop: BTreeSet<DesktopRequest>,
    views: Vec<AppView>,
    commands: Vec<AppCommand>,
    tools: Vec<LentTool>,
    source: Option<AppSource>,
    assets: BTreeMap<String, AssetIntegrity>,
    json: Vec<u8>,
}

#[derive(Debug)]
struct AssetIntegrity {
    size_bytes: u64,
    sha256: [u8; 32],
}

impl PackageManifest {
    pub fn app_id(&self) -> &ExtensionAppId {
        &self.app_id
    }

    pub fn package_version(&self) -> &str {
        &self.package_version
    }

    pub fn entrypoint(&self) -> &str {
        &self.entrypoint
    }

    pub fn icon(&self) -> Option<&str> {
        self.icon.as_deref()
    }

    pub fn server(&self) -> Option<&AppServer> {
        self.server.as_ref()
    }

    pub fn requested_capabilities(&self) -> &BTreeSet<PluginRight> {
        &self.requested_capabilities
    }

    pub fn keeps_sessions(&self) -> bool {
        asks_to_change_sessions(&self.requested_capabilities)
    }

    pub fn desktop(&self) -> &BTreeSet<DesktopRequest> {
        &self.desktop
    }

    pub fn views(&self) -> &[AppView] {
        &self.views
    }

    pub fn commands(&self) -> &[AppCommand] {
        &self.commands
    }

    pub fn tools(&self) -> &[LentTool] {
        &self.tools
    }

    pub fn asks_for_sidebar(&self) -> bool {
        self.views
            .iter()
            .any(|view| view.places().contains(&ViewPlace::Sidebar))
    }

    pub fn source(&self) -> Option<&AppSource> {
        self.source.as_ref()
    }

    pub fn declared(&self) -> impl Iterator<Item = (&str, u64)> {
        self.assets
            .iter()
            .map(|(path, asset)| (path.as_str(), asset.size_bytes))
    }

    pub fn digest(&self) -> String {
        use sha2::{Digest, Sha256};
        hex::encode(Sha256::digest(&self.json))
    }

    pub fn json(&self) -> &[u8] {
        &self.json
    }

    #[cfg(feature = "disposable-store")]
    pub(crate) fn asset_count(&self) -> usize {
        self.assets.len()
    }

    #[cfg(feature = "disposable-store")]
    pub(crate) fn check_held_asset_size(
        &self,
        path: &str,
        bytes: usize,
    ) -> Result<(), PackageError> {
        let asset = self.assets.get(path).ok_or(PackageError::UndeclaredAsset)?;
        super::asset_integrity::check_size(bytes, asset.size_bytes)
            .map_err(PackageError::AssetIntegrity)
    }

    pub fn verify_held(
        self,
        assets: BTreeMap<String, Vec<u8>>,
    ) -> Result<VerifiedPackage, PackageError> {
        if assets.len() > MAX_FILES {
            return Err(PackageError::TooManyFiles);
        }
        if assets.keys().any(|path| !self.assets.contains_key(path)) {
            return Err(PackageError::UndeclaredAsset);
        }
        for (path, integrity) in &self.assets {
            let bytes = assets.get(path).ok_or(PackageError::MissingAsset)?;
            verify_asset(&self.app_id, bytes, integrity.size_bytes, integrity.sha256)
                .map_err(PackageError::AssetIntegrity)?;
        }
        Ok(VerifiedPackage {
            manifest: self,
            assets,
        })
    }
}

#[derive(Debug)]
pub struct VerifiedPackage {
    manifest: PackageManifest,
    assets: BTreeMap<String, Vec<u8>>,
}

impl VerifiedPackage {
    pub fn manifest(&self) -> &PackageManifest {
        &self.manifest
    }

    pub fn digest(&self) -> String {
        self.manifest.digest()
    }

    pub fn asset(&self, path: &str) -> Option<&[u8]> {
        self.assets.get(path).map(Vec::as_slice)
    }

    pub fn assets(&self) -> impl Iterator<Item = (&str, &[u8])> {
        self.assets
            .iter()
            .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
    }
}

pub(crate) struct ManifestDeclarations {
    pub app_id: ExtensionAppId,
    pub package_version: String,
    pub entrypoint: String,
    pub icon: Option<String>,
    pub server: Option<(String, String)>,
    pub requested_capabilities: Vec<String>,
    pub desktop: Vec<String>,
    pub views: Option<Vec<ViewDeclaration>>,
    pub commands: Option<Vec<CommandDeclaration>>,
    pub tools: Option<Vec<ToolDeclaration>>,
    pub source: Option<String>,
    pub assets: Vec<AssetDeclaration>,
}

pub(crate) fn validate_declarations(
    input: ManifestDeclarations,
    json: Vec<u8>,
) -> Result<PackageManifest, PackageError> {
    if input.package_version.trim().is_empty() {
        return Err(PackageError::InvalidPackageVersion);
    }
    if input.assets.len() > MAX_FILES {
        return Err(PackageError::TooManyFiles);
    }
    let mut requested_capabilities = BTreeSet::new();
    for name in &input.requested_capabilities {
        let capability =
            PluginRight::named(name).ok_or(PackageError::InvalidRequestedCapabilities)?;
        if !requested_capabilities.insert(capability) {
            return Err(PackageError::InvalidRequestedCapabilities);
        }
    }
    let mut desktop = BTreeSet::new();
    for name in &input.desktop {
        let request =
            DesktopRequest::from_declaration(name).ok_or(PackageError::InvalidDesktopRequests)?;
        if !desktop.insert(request) {
            return Err(PackageError::InvalidDesktopRequests);
        }
    }

    let mut assets = BTreeMap::new();
    for asset in input.assets {
        if !canonical(&asset.path) {
            return Err(PackageError::InvalidPath);
        }
        if assets
            .insert(
                asset.path,
                AssetIntegrity {
                    size_bytes: asset.size_bytes,
                    sha256: asset.sha256,
                },
            )
            .is_some()
        {
            return Err(PackageError::ConflictingPaths);
        }
    }
    for path in assets.keys() {
        if path
            .match_indices('/')
            .any(|(index, _)| assets.contains_key(&path[..index]))
        {
            return Err(PackageError::ConflictingPaths);
        }
    }
    if !input.entrypoint.ends_with(".html") || !assets.contains_key(&input.entrypoint) {
        return Err(PackageError::InvalidEntrypoint);
    }
    if input
        .icon
        .as_ref()
        .is_some_and(|path| !assets.contains_key(path))
    {
        return Err(PackageError::InvalidIcon);
    }

    let server = match input.server {
        None => None,
        Some((entry, runtime)) => {
            let runtime =
                ServerRuntime::from_declaration(&runtime).ok_or(PackageError::InvalidServer)?;
            let script = entry.ends_with(".js")
                || entry.ends_with(".mjs")
                || (runtime == ServerRuntime::Bun && entry.ends_with(".ts"));
            if !script
                || !assets.contains_key(&entry)
                || entry == input.entrypoint
                || requested_capabilities.is_empty()
            {
                return Err(PackageError::InvalidServer);
            }
            Some(AppServer { entry, runtime })
        }
    };
    if server.is_some() {
        desktop.insert(DesktopRequest::LocalCode);
    }
    let views = validate_views(
        input.views,
        server.is_some(),
        asks_to_change_sessions(&requested_capabilities),
    )?;
    let commands = validate_commands(input.commands, &views)?;
    let tools = validate_tools_everywhere(input.tools, &views)?;
    let source = input
        .source
        .map(AppSource::new)
        .transpose()
        .map_err(|_| PackageError::InvalidSource)?;

    Ok(PackageManifest {
        app_id: input.app_id,
        package_version: input.package_version,
        entrypoint: input.entrypoint,
        icon: input.icon,
        server,
        requested_capabilities,
        desktop,
        views,
        commands,
        tools,
        source,
        assets,
        json,
    })
}

fn asks_to_change_sessions(requested: &BTreeSet<PluginRight>) -> bool {
    requested
        .iter()
        .any(|right| right.included().contains(&PluginRight::SessionsChange))
}

fn canonical(path: &str) -> bool {
    path.len() <= MAX_PATH_BYTES
        && path.split('/').count() <= MAX_COMPONENTS
        && path.split('/').all(canonical_component)
}

fn canonical_component(part: &str) -> bool {
    let stem = part.split('.').next().unwrap_or_default();
    let reserved = matches!(stem, "con" | "prn" | "aux" | "nul")
        || ["com", "lpt"].iter().any(|prefix| {
            stem.strip_prefix(prefix)
                .is_some_and(|suffix| matches!(suffix.as_bytes(), [b'0'..=b'9']))
        });
    !reserved
        && part.len() <= MAX_COMPONENT_BYTES
        && part
            .as_bytes()
            .first()
            .is_some_and(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        && !part.ends_with('.')
        && part.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"._-".contains(&byte)
        })
}

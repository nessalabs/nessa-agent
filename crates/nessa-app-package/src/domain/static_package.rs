use std::collections::{BTreeMap, BTreeSet};

use nessa_apps_core::source::AppSource;
use nessa_types::app_identity::{ExtensionAppId, ExtensionAppIdError};

use super::asset_integrity::{verify_asset, AssetIntegrityError};
use super::command::{validate_commands, AppCommand, CommandDeclaration};
use super::desktop::DesktopRequest;
use super::view::{validate_views, AppView, ViewDeclaration, ViewPlace};

/// Maximum JSON manifest size before decoding.
pub const MAX_MANIFEST_BYTES: usize = 64 * 1024;
/// Maximum number of declared static assets, including the entrypoint.
pub const MAX_FILES: usize = 128;
/// Maximum byte length of a relative asset path.
pub const MAX_PATH_BYTES: usize = 240;
const MAX_COMPONENT_BYTES: usize = 64;
const MAX_COMPONENTS: usize = 8;

/// Why a manifest and its held assets could not form a verified package.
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
    /// The server names no declared script, or a runtime Nessa does not run,
    /// or the package asks for nothing in Nessa, so its server could never
    /// sign in.
    InvalidServer,
    /// A `desktop` request Nessa does not know, or one named twice.
    InvalidDesktopRequests,
    InvalidViews,
    InvalidCommands,
    InvalidSource,
    InvalidDigest,
    MissingAsset,
    UndeclaredAsset,
    AssetIntegrity(AssetIntegrityError),
}

/// A requested capability declared by a package. This is not a permission.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum RequestedCapability {
    List,
    Read,
    Create,
    Subscribe,
    Stop,
    /// Send a message in, or steer, one of the app's own conversations.
    Send,
    Issues,
    AllIssues,
    Artifacts,
    Tabs,
    ReadOthers,
    AllChats,
    Github,
    Records,
}

impl RequestedCapability {
    /// The capability as a manifest declares it.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::List => "list",
            Self::Read => "read",
            Self::Create => "create",
            Self::Subscribe => "subscribe",
            Self::Stop => "stop",
            Self::Send => "send",
            Self::Issues => "issues",
            Self::AllIssues => "allIssues",
            Self::Artifacts => "artifacts",
            Self::Tabs => "tabs",
            Self::ReadOthers => "readOthers",
            Self::AllChats => "allChats",
            Self::Github => "github",
            Self::Records => "records",
        }
    }

    fn from_declaration(value: &str) -> Option<Self> {
        match value {
            "list" => Some(Self::List),
            "read" => Some(Self::Read),
            "create" => Some(Self::Create),
            "subscribe" => Some(Self::Subscribe),
            "stop" => Some(Self::Stop),
            "send" => Some(Self::Send),
            "issues" => Some(Self::Issues),
            "allIssues" => Some(Self::AllIssues),
            "artifacts" => Some(Self::Artifacts),
            "tabs" => Some(Self::Tabs),
            "readOthers" => Some(Self::ReadOthers),
            "allChats" => Some(Self::AllChats),
            "github" => Some(Self::Github),
            "records" => Some(Self::Records),
            _ => None,
        }
    }
}

/// The program a dynamic app runs beside its window, as `node` or `bun`.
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

    /// The runtime's name, as the manifest declares it and the program it runs.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Node => "node",
            Self::Bun => "bun",
        }
    }
}

/// A dynamic app's own program: one of its declared scripts, run by a
/// JavaScript runtime on this computer while the app is open.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppServer {
    entry: String,
    runtime: ServerRuntime,
}

impl AppServer {
    /// The declared script the runtime starts.
    pub fn entry(&self) -> &str {
        &self.entry
    }

    /// The runtime that runs it.
    pub fn runtime(&self) -> ServerRuntime {
        self.runtime
    }
}

pub(crate) struct AssetDeclaration {
    pub path: String,
    pub size_bytes: u64,
    pub sha256: [u8; 32],
}

/// Validated declarations, ready to be bound to their held asset bytes.
#[derive(Debug)]
pub struct PackageManifest {
    app_id: ExtensionAppId,
    package_version: String,
    entrypoint: String,
    icon: Option<String>,
    server: Option<AppServer>,
    requested_capabilities: BTreeSet<RequestedCapability>,
    desktop: BTreeSet<DesktopRequest>,
    views: Vec<AppView>,
    commands: Vec<AppCommand>,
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
    /// The canonical extension app identity.
    pub fn app_id(&self) -> &ExtensionAppId {
        &self.app_id
    }

    /// The version label declared by the package.
    pub fn package_version(&self) -> &str {
        &self.package_version
    }

    /// The exact declared HTML entrypoint path.
    pub fn entrypoint(&self) -> &str {
        &self.entrypoint
    }

    /// The exact declared icon asset path, if present.
    pub fn icon(&self) -> Option<&str> {
        self.icon.as_deref()
    }

    /// The program the app runs beside its window, when it is a dynamic app.
    pub fn server(&self) -> Option<&AppServer> {
        self.server.as_ref()
    }

    /// The capabilities the package declares it would like to use.
    pub fn requested_capabilities(&self) -> &BTreeSet<RequestedCapability> {
        &self.requested_capabilities
    }

    /// What the package asks for on this computer: notifications, a tray
    /// item, and running its program when it has a server. Asking grants
    /// nothing (`DesktopGrants`).
    pub fn desktop(&self) -> &BTreeSet<DesktopRequest> {
        &self.desktop
    }

    pub fn views(&self) -> &[AppView] {
        &self.views
    }

    pub fn commands(&self) -> &[AppCommand] {
        &self.commands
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

    /// The original validated JSON, preserved for later revalidation.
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

    /// Bind the declarations to exactly the supplied held bytes.
    ///
    /// # Errors
    ///
    /// Rejects missing, undeclared or changed assets.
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

/// One owned record of a manifest and the exact static bytes it describes.
#[derive(Debug)]
pub struct VerifiedPackage {
    manifest: PackageManifest,
    assets: BTreeMap<String, Vec<u8>>,
}

impl VerifiedPackage {
    /// The validated manifest associated with the checked bytes.
    pub fn manifest(&self) -> &PackageManifest {
        &self.manifest
    }

    /// The lowercase hex SHA-256 of the exact manifest bytes. The manifest
    /// declares every asset's size and digest, and verification held the
    /// bytes to them, so this one value names the whole package: two
    /// packages with the same digest hold the same bytes.
    pub fn digest(&self) -> String {
        self.manifest.digest()
    }

    /// Look up verified bytes by their exact declared path.
    pub fn asset(&self, path: &str) -> Option<&[u8]> {
        self.assets.get(path).map(Vec::as_slice)
    }

    /// Iterate in path order over the verified assets.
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
    /// `(entry, runtime)` as declared.
    pub server: Option<(String, String)>,
    pub requested_capabilities: Vec<String>,
    pub desktop: Vec<String>,
    pub views: Option<Vec<ViewDeclaration>>,
    pub commands: Option<Vec<CommandDeclaration>>,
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
        let capability = RequestedCapability::from_declaration(name)
            .ok_or(PackageError::InvalidRequestedCapabilities)?;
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
            // A server signs in with the app's credential, and an app that
            // asks for nothing is issued none.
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
    let views = validate_views(input.views, server.is_some())?;
    let commands = validate_commands(input.commands, &views)?;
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
        source,
        assets,
        json,
    })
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

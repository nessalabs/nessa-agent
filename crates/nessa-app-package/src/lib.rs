#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod application;
mod domain;
mod infrastructure;

pub use application::desktop_policy::{
    AppDesktopPolicyEvaluator, DesktopAction, DesktopDecision, DesktopFacts,
};
pub use application::lending_policy::{LentToolDecision, LentToolFacts, LentToolPolicyEvaluator};
pub use application::version_policy::{
    AppVersionPolicyEvaluator, TeamRules, VersionAction, VersionDecision, VersionFacts,
};
pub use domain::asset_integrity::{verify_asset, AssetIntegrityError, VerifiedAsset};
pub use domain::command::{AppCommand, CommandSubject, MAX_COMMANDS};
pub use domain::desktop::{
    clip, CallRefusal, DesktopCall, DesktopGrants, DesktopRequest, NoticeRequest, RateWindow, Tag,
    TrayItem, TrayMenu, MAX_CALL_BYTES, MAX_LABEL_CHARS, MAX_NOTICES_UP, MAX_TAG_BYTES,
    MAX_TOOLTIP_CHARS, MAX_TRAY_ITEMS, NOTICES_PER_WINDOW, RATE_WINDOW, TRAY_CHANGES_PER_WINDOW,
};
pub use domain::lent_tool::{
    InputRefused, InputType, LentTool, ToolInput, MAX_PACKAGE_TOOLS, MAX_TOOLS,
    MAX_TOOL_DESCRIPTION_CHARS, MAX_TOOL_INPUTS, MAX_TOOL_NAME_BYTES,
};
pub use domain::record::{
    AppRecord, RecordInputError, RecordKey, RecordPage, RecordPrefix, RecordValue, RecordWriter,
    MAX_RECORD_KEY_BYTES,
};
pub use domain::static_package::{
    AppServer, PackageError, PackageManifest, ServerRuntime, VerifiedPackage, MAX_FILES,
    MAX_MANIFEST_BYTES, MAX_PATH_BYTES,
};
pub use domain::view::{
    AppView, ViewOpens, ViewPlace, DEFAULT_VIEW_ID, MAX_VIEWS, MAX_VIEW_TITLE_CHARS,
};
pub use infrastructure::cedar::{
    CedarAppDesktopPolicy, CedarAppVersionPolicy, CedarLentToolPolicy,
};
pub use infrastructure::desktop_call::parse_call;
pub use infrastructure::folder::{read_package_folder, FolderRefusal, APP_MANIFEST};
pub use infrastructure::grants::{DECISIONS, GRANTS, MAX_GRANTS_BYTES};
pub use infrastructure::inline::{
    admit_inline_package, encode_inline_package, fits_inline, scaffold_inline_package,
    scaffold_inline_page_package, verify_inline_package, InlineAsset, InlinePackage, InlineRefusal,
    MAX_ENCODED_BYTES, MAX_INLINE_BYTES, MAX_PACKAGE_ASSETS, MAX_PACKAGE_BYTES,
    MAX_PACKAGE_VERSION_BYTES, MAX_PAGE_BYTES,
};
pub use infrastructure::launcher::{
    content_security_policy_for_html, content_type, launcher_record, read_launcher_record,
    LauncherRefusal, APP_CONTENT_SECURITY_POLICY, LAUNCHER_RECORD, MAX_LAUNCHER_RECORD_BYTES,
    RUNNING_LOCK, RUNNING_PID,
};
pub use infrastructure::lent_call::lent_call_params;
pub use infrastructure::manifest::declared_tools;
pub use infrastructure::manifest::{
    parse_manifest, scaffold_package, scaffold_page_package, verify_package,
};
pub use infrastructure::server::{
    find_runtime, ready_proof, start_server, AppCredentialRecord, LaunchTokens, Loopback,
    RunningServer, ServerClock, ServerFiles, ServerLaunch, ServerPorts, ServerProcess,
    ServerProcesses, ServerRefusal, SystemLaunchTokens, SystemLoopback, SystemServerClock,
    SystemServerFiles, APP_CREDENTIAL, MAX_APP_CREDENTIAL_BYTES, READY_PATH, SERVER_FOLDER,
    SERVER_LOG,
};
pub use infrastructure::server_process::SystemServerProcesses;
pub use infrastructure::shipped::{shipped_package, shipped_version, ShippedRefusal};

#[cfg(feature = "disposable-store")]
pub use infrastructure::installed_app::InstalledApp;
#[cfg(feature = "disposable-store")]
pub use infrastructure::installed_store::{
    AppEnding, AppSetup, AppsRequester, DroppedApproval, InstalledAppStore, LoweredTrust,
    RenamedPermissions, StoreError, MAX_APPROVED_VERSIONS, MAX_BLOCKED_SOURCES,
};
pub use infrastructure::record_json::read_record_value;
#[cfg(feature = "disposable-store")]
pub use infrastructure::record_store::{MAX_PAGE_RECORDS, MAX_PAGE_WIRE_BYTES};

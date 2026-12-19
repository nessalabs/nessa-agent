//! Installed static apps on the desktop: the system's Install/Cancel before an
//! install, and each installed app as an app of its own.
//!
//! ```text
//! desktop page ──installed_app_confirm──▶ native dialog ──▶ Install | Cancel
//! desktop page ──installed_app_place (package, digest)──▶ verify again
//!     ──▶ launcher (app_launchers.rs): its own .app / folder, icon, menu entry
//! desktop page ──installed_app_open──▶ place, then run it: its own process
//!     (nessa-app-host), its own Dock or taskbar entry, no network
//! desktop page ──installed_app_stop──▶ that process ended
//! desktop page ──installed_app_remove──▶ launcher and menu entry gone
//! Install pressed ── the next place of those bytes ──▶ grants.json: what the
//!     app asks for on this computer (notifications, a tray item, running
//!     its own program) is granted
//! desktop page ──installed_app_set_grant──▶ grants.json, read by the app's
//!     own host within a quarter second: what goes is taken back at once.
//!     Running its own program is turned on only after its own dialog, and
//!     the app is stopped first either way
//! every grants change ──▶ GrantAudit (installed-apps-grants.jsonl) before
//!     it is reported done; what those grants allow is Cedar's
//!     (`AppDesktopPolicyEvaluator`)
//! desktop page ──installed_app_keep_only (the gateway's list)──▶ any other
//!     launcher stopped and removed: one left by an uninstall that failed
//!     halfway, or made from another client
//! desktop page ──installed_app_credential (a dynamic app's, from
//!     apps.issueCredential)──▶ kept in its launcher, this user's alone, with
//!     where the gateway publishes its endpoint
//! watcher ──running set changed──▶ `nessa://installed-apps-changed`
//! ```
//!
//! The gateway is the authority on what is installed; the desktop page reads
//! a package from it (`apps.read`) and hands it here. The host verifies those
//! bytes itself before writing a launcher, so a page cannot place bytes other
//! than a package whose digest it named. An app's page has no gateway
//! credential and no command to call, and keeps running with Nessa's main
//! window, or Nessa itself, closed. A dynamic app's own server, which its app
//! host runs, signs in with the app's credential (`nessa_app_package::
//! start_server`).

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use nessa_app_package::{
    verify_inline_package, AppCredentialRecord, AppDesktopPolicyEvaluator, CedarAppDesktopPolicy,
    DesktopAction, DesktopDecision, DesktopFacts, DesktopGrants, DesktopRequest, InlineAsset,
    InlinePackage, PackageManifest, ServerRuntime, VerifiedPackage,
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};

use crate::app_grant_audit::FileGrantAudit;
use crate::app_launchers::AppLaunchers;
use crate::composition::HostDependencies;
use crate::desktop_window::DESKTOP_WINDOW;
use crate::host;

/// How often the watcher looks at which apps are running. An app can be
/// opened from Finder, Launchpad or the menu, or quit from its own menu, and
/// none of those tell Nessa.
const WATCH_EVERY: Duration = Duration::from_millis(750);
/// How long before a dynamic app's credential ends Settings issues a new one
/// on Open, so an app opened from the Dock later still signs in.
const RENEW_BEFORE: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// A package as the desktop page hands it over.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct HandedPackage {
    pub manifest: String,
    pub assets: Vec<HandedAsset>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct HandedAsset {
    pub path: String,
    pub bytes: String,
}

/// Why a package was not placed.
#[derive(Debug, PartialEq, Eq)]
pub enum OpenRefusal {
    /// The bytes do not verify against their manifest.
    Invalid,
    /// They verify, but not as the app or digest named.
    NotThePackageNamed,
}

impl OpenRefusal {
    fn words(&self) -> String {
        match self {
            Self::Invalid => "the package does not verify".to_owned(),
            Self::NotThePackageNamed => "the package is not the one named".to_owned(),
        }
    }
}

/// `package`, verified as `app_id`'s with `digest`, or why not.
pub fn verify_handed(
    app_id: &str,
    package: HandedPackage,
    digest: &str,
) -> Result<VerifiedPackage, OpenRefusal> {
    let inline = InlinePackage {
        manifest_base64: package.manifest,
        assets: package
            .assets
            .into_iter()
            .map(|asset| InlineAsset {
                path: asset.path,
                bytes_base64: asset.bytes,
            })
            .collect(),
    };
    let verified = verify_inline_package(&inline).map_err(|_| OpenRefusal::Invalid)?;
    if verified.manifest().app_id().as_str() != app_id || verified.digest() != digest {
        return Err(OpenRefusal::NotThePackageNamed);
    }
    Ok(verified)
}

/// Whether `app_id` is an app identity at all.
fn is_app(app_id: &str) -> bool {
    nessa_types::app_identity::ExtensionAppId::new(app_id).is_ok()
}

/// The system's dialogs and the desktop page, as installed apps need them.
/// Composition gives the native one (`native_installed_apps`); tests stand in.
pub trait AppSystem: Send + Sync {
    /// Ask the person `question` under `title`, with `yes` and Cancel,
    /// answering `answer` once with whether they chose `yes` (a dismissal is
    /// Cancel).
    fn ask(&self, title: &str, question: String, yes: &str, answer: Box<dyn FnOnce(bool) + Send>);
    /// Tell the desktop page that apps started or stopped.
    fn changed(&self);
}

/// Where launchers are kept and what runs them: the computer's own
/// (`AppLaunchers`) in composition, a stand-in in tests.
pub trait Launchers: Send + Sync {
    /// Write `package`'s launcher; nothing when it already holds it.
    fn place(&self, package: &VerifiedPackage) -> Result<(), String>;
    /// Run `app`, or bring it forward; done once it runs.
    fn launch(&self, app: &str) -> Result<(), String>;
    /// End `app`'s process; nothing when it is not running.
    fn stop(&self, app: &str) -> Result<(), String>;
    /// Remove `app`'s launcher; refused while it runs, nothing when absent.
    fn remove(&self, app: &str) -> Result<(), String>;
    /// The apps with a launcher, in name order.
    fn placed(&self) -> Vec<String>;
    /// The apps running now, in name order.
    fn running(&self) -> Vec<String>;
    /// Keep a dynamic app's credential `record` in its placed launcher.
    fn keep_credential(&self, app: &str, record: &[u8]) -> Result<(), String>;
    /// The credential record `app`'s launcher holds, if any.
    fn credential(&self, app: &str) -> Option<Vec<u8>>;
    /// The verified package `app`'s launcher holds, if it has one.
    fn record(&self, app: &str) -> Option<VerifiedPackage>;
    /// Remove the credential `app`'s launcher holds; nothing when none.
    fn forget_credential(&self, app: &str) -> Result<(), String>;
    /// Keep `grants` in `app`'s placed launcher, for its host to read.
    fn keep_grants(&self, app: &str, grants: &[u8]) -> Result<(), String>;
    /// The grants file `app`'s launcher holds, if any.
    fn grants(&self, app: &str) -> Option<Vec<u8>>;
    /// Move the decisions `app`'s host recorded out of its launcher, to wait
    /// there until the audit keeps them; nothing when it recorded none.
    fn set_aside_decisions(&self, app: &str) -> Result<(), String>;
    /// The decisions set aside and not yet kept, by app.
    fn aside_decisions(&self) -> Result<Vec<(String, Vec<u8>)>, String>;
    /// Drop `app`'s set-aside decisions once the audit kept them.
    fn forget_aside_decisions(&self, app: &str) -> Result<(), String>;
}

/// What an app asks for on this computer, and what is granted, as Settings
/// shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct GrantsView {
    pub requested: Vec<&'static str>,
    pub granted: Vec<&'static str>,
}

fn names(requests: &BTreeSet<DesktopRequest>) -> Vec<&'static str> {
    requests.iter().map(|request| request.as_str()).collect()
}

/// Why an app's grants changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GrantCause {
    /// The person pressed Install in the dialog that named them.
    InstallDialog,
    /// The person turned a switch in Settings.
    Settings,
    /// Other bytes were placed: what was granted for the old ones is gone.
    NewBytes,
    /// The app's launcher was removed: uninstalled here, or reconciled to
    /// the gateway's list.
    Removed,
}

impl GrantCause {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InstallDialog => "installDialog",
            Self::Settings => "settings",
            Self::NewBytes => "newBytes",
            Self::Removed => "removed",
        }
    }

    /// Who made the change: the person's own yes or switch, or Nessa
    /// keeping grants pinned to the bytes they were made for.
    pub fn initiator(self) -> &'static str {
        match self {
            Self::InstallDialog | Self::Settings => "person",
            Self::NewBytes | Self::Removed => "nessa",
        }
    }
}

/// One change to an app's grants, as it is kept for audit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GrantChange {
    pub app: String,
    /// The digest the grants were for before, and are for after.
    pub before_digest: Option<String>,
    pub after_digest: Option<String>,
    pub before: Vec<&'static str>,
    pub after: Vec<&'static str>,
    pub cause: GrantCause,
}

/// Where grant changes are kept. A change is reported done only once kept.
pub trait GrantAudit: Send + Sync {
    fn record(&self, change: &GrantChange) -> Result<(), String>;
    /// Keep the decisions `app`'s host recorded, as it goes.
    fn keep_decisions(&self, app: &str, lines: &[u8]) -> Result<(), String>;
}

/// Where the gateway this Nessa runs publishes its endpoint, for a dynamic
/// app's server to find it as any Nessa client on this computer does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GatewayPlace {
    pub stage: String,
    pub data_dir: Option<String>,
    pub instance: Option<String>,
}

/// The time of day, for when a kept credential ends.
pub trait WallClock: Send + Sync {
    /// Now, in Unix seconds; None when the clock cannot be read.
    fn now(&self) -> Option<u64>;
}

/// The system's own clock.
pub struct SystemClock;

impl WallClock for SystemClock {
    fn now(&self) -> Option<u64> {
        nessa_timer::clock::wall_now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()
            .map(|since| since.as_secs())
    }
}

/// Installed apps on this desktop: their launchers, and the system that asks.
pub struct InstalledApps {
    launchers: Arc<dyn Launchers>,
    system: Arc<dyn AppSystem>,
    policy: Arc<dyn AppDesktopPolicyEvaluator>,
    audit: Arc<dyn GrantAudit>,
    gateway: GatewayPlace,
    clock: Arc<dyn WallClock>,
    /// One change to the launchers at a time, so a reconcile never removes a
    /// launcher placed while it ran.
    changing: Mutex<()>,
    /// The digest each app's person pressed Install for, until those bytes
    /// are placed: what they were shown it asks for is then granted.
    approved: Mutex<HashMap<String, String>>,
}

impl InstalledApps {
    pub fn new(
        launchers: Arc<dyn Launchers>,
        system: Arc<dyn AppSystem>,
        policy: Arc<dyn AppDesktopPolicyEvaluator>,
        audit: Arc<dyn GrantAudit>,
        gateway: GatewayPlace,
        clock: Arc<dyn WallClock>,
    ) -> Self {
        Self {
            launchers,
            system,
            policy,
            audit,
            gateway,
            clock,
            changing: Mutex::new(()),
            approved: Mutex::default(),
        }
    }

    fn change(&self) -> std::sync::MutexGuard<'_, ()> {
        self.changing.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The person's Install or Cancel for `package`, once it verifies as
    /// the one `digest` names. What the dialog says the app does is read
    /// from those verified bytes, never from what the page says of them.
    pub async fn confirm(
        &self,
        app_id: &str,
        package: HandedPackage,
        digest: &str,
    ) -> Result<bool, String> {
        let verified = verify_handed(app_id, package, digest).map_err(|refusal| refusal.words())?;
        let manifest = verified.manifest();
        let capabilities: Vec<String> = manifest
            .requested_capabilities()
            .iter()
            .map(|capability| capability.as_str().to_owned())
            .collect();
        let allowed = capability_sentence(&capabilities)?;
        let desktop = desktop_sentence(manifest.desktop());
        let runs = runs_sentence(manifest);
        let version = manifest.package_version();
        let short = &digest[..12];
        let (answer, asked) = tokio::sync::oneshot::channel();
        self.system.ask(
            "Install app",
            format!(
                "Install {app_id} {version}?\n\nPackage {short}… is the one you reviewed. {runs}{allowed}{desktop}"
            ),
            "Install",
            Box::new(move |yes| {
                let _ = answer.send(yes);
            }),
        );
        let yes = asked.await.unwrap_or(false);
        if yes {
            self.approved
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(app_id.to_owned(), digest.to_owned());
        }
        Ok(yes)
    }

    /// The grants file `app`'s launcher holds, when one reads.
    fn held_grants(&self, app: &str) -> Option<DesktopGrants> {
        self.launchers
            .grants(app)
            .and_then(|bytes| DesktopGrants::decode(&bytes))
    }

    /// Whether Cedar lets `package` take `action` under `grants`.
    fn allows(
        &self,
        package: &VerifiedPackage,
        grants: Option<&DesktopGrants>,
        action: DesktopAction,
    ) -> bool {
        let facts = DesktopFacts {
            app: package.manifest().app_id().as_str(),
            digest: &package.digest(),
            asks: package.manifest().desktop(),
            grants,
        };
        self.policy.decide(&facts, action) == DesktopDecision::Allow
    }

    /// Keep `after` as `app`'s grants and its audit record. A change that
    /// grants more is undone when its record cannot be kept; one that takes
    /// away stays taken away, and either says the record failed.
    fn change_grants(
        &self,
        app: &str,
        after: Option<DesktopGrants>,
        cause: GrantCause,
    ) -> Result<(), String> {
        let before = self.held_grants(app);
        if before == after {
            return Ok(());
        }
        let empty = BTreeSet::new();
        fn held<'a>(
            grants: &'a Option<DesktopGrants>,
            empty: &'a BTreeSet<DesktopRequest>,
        ) -> &'a BTreeSet<DesktopRequest> {
            grants.as_ref().map_or(empty, |grants| grants.granted())
        }
        let widens = after.as_ref().is_some_and(|after| {
            let had = before
                .as_ref()
                .filter(|before| before.digest() == after.digest())
                .map_or(&empty, |before| before.granted());
            !after.granted().is_subset(had)
        });
        if let Some(grants) = &after {
            self.launchers.keep_grants(app, &grants.encode())?;
        }
        let change = GrantChange {
            app: app.to_owned(),
            before_digest: before.as_ref().map(|grants| grants.digest().to_owned()),
            after_digest: after.as_ref().map(|grants| grants.digest().to_owned()),
            before: names(held(&before, &empty)),
            after: names(held(&after, &empty)),
            cause,
        };
        if let Err(error) = self.audit.record(&change) {
            if widens {
                let undo = before.unwrap_or_else(|| {
                    DesktopGrants::new(
                        after.as_ref().map_or("", |grants| grants.digest()),
                        BTreeSet::new(),
                    )
                });
                self.launchers.keep_grants(app, &undo.encode())?;
            }
            return Err(format!(
                "could not keep a record of the change to {app}'s permissions: {error}"
            ));
        }
        Ok(())
    }

    /// The grants `package`'s launcher holds once it is placed. Bytes the
    /// person pressed Install for are granted what the dialog said they ask
    /// for; any other bytes keep what was granted for them, and grants made
    /// for other bytes are taken back.
    fn settle_grants(&self, package: &VerifiedPackage) -> Result<(), String> {
        let app = package.manifest().app_id().as_str();
        let digest = package.digest();
        let approved = {
            let mut approved = self.approved.lock().unwrap_or_else(PoisonError::into_inner);
            match approved.get(app) {
                Some(named) if *named == digest => approved.remove(app).is_some(),
                _ => false,
            }
        };
        if approved {
            let granted = DesktopGrants::new(digest, package.manifest().desktop().clone());
            return self.change_grants(app, Some(granted), GrantCause::InstallDialog);
        }
        match self.held_grants(app) {
            Some(held) if held.digest() != digest => self.change_grants(
                app,
                Some(DesktopGrants::new(digest, BTreeSet::new())),
                GrantCause::NewBytes,
            ),
            _ => Ok(()),
        }
    }

    /// What `app_id` asks for on this computer, and what Cedar lets it do
    /// now.
    pub fn grants(&self, app_id: &str) -> Result<GrantsView, String> {
        if !is_app(app_id) {
            return Err("not an app identity".into());
        }
        let Some(package) = self.launchers.record(app_id) else {
            return Ok(GrantsView::default());
        };
        let held = self.held_grants(app_id);
        let granted = package
            .manifest()
            .desktop()
            .iter()
            .copied()
            .filter(|request| self.allows(&package, held.as_ref(), action_of(*request)))
            .collect();
        Ok(GrantsView {
            requested: names(package.manifest().desktop()),
            granted: names(&granted),
        })
    }

    /// Ask the person whether `app_id`'s placed bytes may run their own
    /// program on this computer: the digest they said yes for, or None.
    pub async fn consent_to_local_code(&self, app_id: &str) -> Result<Option<String>, String> {
        if !is_app(app_id) {
            return Err("not an app identity".into());
        }
        let package = self
            .launchers
            .record(app_id)
            .ok_or_else(|| format!("{app_id} has no launcher"))?;
        if package.manifest().server().is_none() {
            return Err(format!("{app_id} has no program of its own"));
        }
        let runs = runs_sentence(package.manifest());
        let (answer, asked) = tokio::sync::oneshot::channel();
        self.system.ask(
            "Run app's program",
            format!("Let {app_id} run its own program?\n\n{runs}"),
            "Allow",
            Box::new(move |yes| {
                let _ = answer.send(yes);
            }),
        );
        Ok(asked
            .await
            .unwrap_or(false)
            .then(|| package.digest().to_owned()))
    }

    /// Grant `app_id` the `request` it asks for, or take it away. Its host,
    /// running or not, reads the change from its launcher. Running its own
    /// program is granted only for the bytes `consented` names, the ones the
    /// person said yes to, and the app is stopped before that grant is
    /// given. Taking it away is written first, so a running host ends its
    /// program on its own, then the app's credential goes and it is stopped.
    pub fn set_grant(
        &self,
        app_id: &str,
        request: &str,
        on: bool,
        consented: Option<&str>,
    ) -> Result<GrantsView, String> {
        if !is_app(app_id) {
            return Err("not an app identity".into());
        }
        let request = DesktopRequest::from_name(request).ok_or("not something an app asks for")?;
        {
            let _change = self.change();
            let package = self
                .launchers
                .record(app_id)
                .ok_or_else(|| format!("{app_id} has no launcher"))?;
            if !package.manifest().desktop().contains(&request) {
                return Err(format!("{app_id} does not ask for {}", request.as_str()));
            }
            let digest = package.digest();
            let local_code = request == DesktopRequest::LocalCode;
            if local_code && on {
                if consented != Some(digest.as_str()) {
                    return Err(format!(
                        "{app_id} changed while you were asked; turn it on again"
                    ));
                }
                self.launchers.stop(app_id)?;
            }
            let mut granted = self
                .held_grants(app_id)
                .filter(|held| held.digest() == digest)
                .map(|held| held.granted().clone())
                .unwrap_or_default();
            if on {
                granted.insert(request);
            } else {
                granted.remove(&request);
            }
            self.change_grants(
                app_id,
                Some(DesktopGrants::new(digest, granted)),
                GrantCause::Settings,
            )?;
            if local_code && !on {
                let forgotten = self.launchers.forget_credential(app_id);
                let stopped = self.launchers.stop(app_id);
                self.system.changed();
                forgotten.and(stopped)?;
            } else if local_code {
                self.system.changed();
            }
        }
        self.grants(app_id)
    }

    /// Write `app_id`'s launcher once `package` verifies as the one `digest`
    /// names, so it is in Applications or the menu.
    pub fn place(&self, app_id: &str, package: HandedPackage, digest: &str) -> Result<(), String> {
        let verified = verify_handed(app_id, package, digest).map_err(|refusal| refusal.words())?;
        let _change = self.change();
        self.launchers.place(&verified)?;
        self.settle_grants(&verified)
    }

    /// Place `app_id` as `place` does, then run it, or bring it forward.
    /// Done once it runs; an app that does not start is an error.
    pub fn open(&self, app_id: &str, package: HandedPackage, digest: &str) -> Result<(), String> {
        let verified = verify_handed(app_id, package, digest).map_err(|refusal| refusal.words())?;
        let _change = self.change();
        self.launchers.place(&verified)?;
        self.settle_grants(&verified)?;
        let launched = self.launchers.launch(app_id);
        self.system.changed();
        launched
    }

    /// End `app_id`'s process; nothing when it is not running.
    pub fn stop(&self, app_id: &str) -> Result<(), String> {
        if !is_app(app_id) {
            return Err("not an app identity".into());
        }
        let _change = self.change();
        let stopped = self.launchers.stop(app_id);
        self.system.changed();
        stopped
    }

    /// Remove `app_id`'s launcher, after it has stopped.
    pub fn remove(&self, app_id: &str) -> Result<(), String> {
        if !is_app(app_id) {
            return Err("not an app identity".into());
        }
        let _change = self.change();
        self.remove_launcher(app_id, GrantCause::Removed)
    }

    /// Remove `app`'s stopped launcher, and keep a record that its grants
    /// went with it.
    /// Its host's decisions are set aside first, so the launcher never takes
    /// the only copy with it; they wait there until the audit keeps them.
    fn remove_launcher(&self, app: &str, cause: GrantCause) -> Result<(), String> {
        let held = self.held_grants(app);
        self.launchers.set_aside_decisions(app)?;
        self.launchers.remove(app)?;
        if let Some(held) = held {
            self.audit
                .record(&GrantChange {
                    app: app.to_owned(),
                    before_digest: Some(held.digest().to_owned()),
                    after_digest: None,
                    before: names(held.granted()),
                    after: Vec::new(),
                    cause,
                })
                .map_err(|error| {
                    format!("{app} was removed, but its record could not be kept: {error}")
                })?;
        }
        self.keep_aside_decisions()
            .map_err(|error| format!("{app} was removed; its decisions wait to be kept: {error}"))
    }

    /// Hand every set-aside decision log to the audit, dropping each once it
    /// is kept. The first refusal, once every other was tried.
    fn keep_aside_decisions(&self) -> Result<(), String> {
        let mut refused = None;
        for (app, lines) in self.launchers.aside_decisions()? {
            let kept = self
                .audit
                .keep_decisions(&app, &lines)
                .and_then(|()| self.launchers.forget_aside_decisions(&app));
            if let Err(error) = kept {
                refused.get_or_insert(error);
            }
        }
        refused.map_or(Ok(()), Err)
    }

    /// Stop and remove every launcher whose app is not in `installed`, the
    /// gateway's list read after the last change: an uninstall that failed
    /// halfway, or one made from another client, leaves no app behind. The
    /// apps removed, or the first refusal once every other was tried.
    pub fn keep_only(&self, installed: &[String]) -> Result<Vec<String>, String> {
        if let Some(odd) = installed.iter().find(|app| !is_app(app)) {
            return Err(format!("{odd} is not an app identity"));
        }
        let _change = self.change();
        let mut removed = Vec::new();
        let mut refused = None;
        for app in self.launchers.placed() {
            if installed.contains(&app) {
                continue;
            }
            let gone = self
                .launchers
                .stop(&app)
                .and_then(|()| self.remove_launcher(&app, GrantCause::Removed));
            match gone {
                Ok(()) => removed.push(app),
                Err(error) => {
                    refused.get_or_insert(error);
                }
            }
        }
        if !removed.is_empty() {
            self.system.changed();
        }
        if let Err(error) = self.keep_aside_decisions() {
            refused.get_or_insert(error);
        }
        match refused {
            Some(error) => Err(error),
            None => Ok(removed),
        }
    }

    pub fn running(&self) -> Vec<String> {
        self.launchers.running()
    }

    /// Keep `credential`, the one the gateway just issued `app_id` and that
    /// lasts until `expires_at`, in its launcher with where the gateway is,
    /// for its server to sign in with.
    pub fn hand_credential(
        &self,
        app_id: &str,
        credential: String,
        expires_at: Option<u64>,
    ) -> Result<(), String> {
        if !is_app(app_id) {
            return Err("not an app identity".into());
        }
        let _change = self.change();
        // A credential is kept only for code this computer lets run.
        let allowed = self.launchers.record(app_id).is_some_and(|package| {
            self.allows(
                &package,
                self.held_grants(app_id).as_ref(),
                DesktopAction::RunLocalCode,
            )
        });
        if !allowed {
            return Err(format!(
                "{app_id} may not run its own program on this computer"
            ));
        }
        let record = AppCredentialRecord {
            credential,
            stage: self.gateway.stage.clone(),
            data_dir: self.gateway.data_dir.clone(),
            instance: self.gateway.instance.clone(),
            expires_at,
        };
        // What the server will refuse to read is refused here, unkept.
        let bytes = record
            .encode()
            .and_then(|bytes| AppCredentialRecord::decode(&bytes).map(|_| bytes))
            .map_err(|refusal| refusal.to_string())?;
        // Kept even while the app runs: issuing it already ended the one
        // before, so the next run must find this one. Settings asks before
        // issuing whether the app runs (`installed_app_running`).
        self.launchers.keep_credential(app_id, &bytes)
    }

    /// Whether `app_id`'s launcher holds a credential that still works for
    /// [`RENEW_BEFORE`] more: the desktop page issues a new one when not.
    /// A clock that cannot be read says not, so the page issues one.
    pub fn has_credential(&self, app_id: &str) -> bool {
        let Some(now) = self.clock.now() else {
            return false;
        };
        is_app(app_id)
            && self
                .launchers
                .credential(app_id)
                .and_then(|bytes| AppCredentialRecord::decode(&bytes).ok())
                .is_some_and(|record| record.lasts_past(now, RENEW_BEFORE.as_secs()))
    }

    /// Tell the desktop page whenever the running set changes, for as long
    /// as Nessa runs.
    pub fn watch(self: &Arc<Self>) {
        let apps = Arc::downgrade(self);
        thread::Builder::new()
            .name("installed-apps-watch".into())
            .spawn(move || {
                let mut seen = Vec::new();
                while let Some(apps) = apps.upgrade() {
                    let now = apps.running();
                    if now != seen {
                        apps.system.changed();
                        seen = now;
                    }
                    drop(apps);
                    nessa_timer::clock::os::sleep(WATCH_EVERY);
                }
            })
            .ok();
    }
}

/// The dialogs and desktop page Tauri talks to.
struct NativeAppSystem(AppHandle);

impl AppSystem for NativeAppSystem {
    fn ask(&self, title: &str, question: String, yes: &str, answer: Box<dyn FnOnce(bool) + Send>) {
        use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
        let dialog = self
            .0
            .dialog()
            .message(question)
            .title(title)
            .kind(MessageDialogKind::Info)
            .buttons(MessageDialogButtons::OkCancelCustom(
                yes.into(),
                "Cancel".into(),
            ));
        let dialog = match self.0.get_webview_window(DESKTOP_WINDOW) {
            Some(desktop) => dialog.parent(&desktop),
            None => dialog,
        };
        dialog.show(answer);
    }

    fn changed(&self) {
        let _ = self
            .0
            .emit_to(DESKTOP_WINDOW, host::INSTALLED_APPS_CHANGED, ());
    }
}

/// The native installed apps, for composition: launchers where this platform
/// keeps apps, watched while Nessa runs.
pub fn native_installed_apps(
    app: &AppHandle,
    stage: &str,
    nessa_folder: Option<&std::path::Path>,
    gateway: GatewayPlace,
) -> Option<Arc<InstalledApps>> {
    let paths = app.path();
    let config = crate::local_data::config_root(app, stage)?;
    let launchers = AppLaunchers::native(
        &paths.home_dir().ok()?,
        &config,
        &paths.data_dir().ok()?,
        stage,
        nessa_folder?,
    )
    .ok()?;
    let policy = match CedarAppDesktopPolicy::new() {
        Ok(policy) => policy,
        Err(error) => {
            tracing::error!(%error, "installed apps are unavailable: their policy does not load");
            return None;
        }
    };
    let apps = Arc::new(InstalledApps::new(
        Arc::new(launchers),
        Arc::new(NativeAppSystem(app.clone())),
        Arc::new(policy),
        Arc::new(FileGrantAudit::new(config.clone(), Arc::new(SystemClock))),
        gateway,
        Arc::new(SystemClock),
    ));
    apps.watch();
    Some(apps)
}

fn only_desktop(window: &WebviewWindow) -> Result<(), String> {
    if window.label() == DESKTOP_WINDOW {
        Ok(())
    } else {
        Err(format!("only the {DESKTOP_WINDOW} window may call this"))
    }
}

fn installed(deps: &HostDependencies) -> Result<Arc<InstalledApps>, String> {
    deps.installed_apps
        .clone()
        .ok_or_else(|| "apps can't be placed on this computer".into())
}

/// The system's Install/Cancel for installing the reviewed package.
#[tauri::command]
pub async fn installed_app_confirm(
    window: WebviewWindow,
    deps: State<'_, HostDependencies>,
    app_id: String,
    package: HandedPackage,
    digest: String,
) -> Result<bool, String> {
    only_desktop(&window)?;
    let apps = installed(&deps)?;
    apps.confirm(&app_id, package, &digest).await
}

/// What installing lets the app do in Nessa, as the Install dialog says it:
/// empty for an app that asks for nothing. A name the gateway does not
/// define is refused, so the dialog never leaves one out.
fn capability_sentence(capabilities: &[String]) -> Result<String, String> {
    let mut verbs = Vec::new();
    for capability in capabilities {
        let verb = match capability.as_str() {
            "list" => "list",
            "read" => "read",
            "create" => "start",
            "subscribe" => "follow",
            "stop" => "stop",
            "send" => "send messages in",
            _ => return Err("not an app to install".into()),
        };
        if verbs.contains(&verb) {
            return Err("not an app to install".into());
        }
        verbs.push(verb);
    }
    let Some((last, rest)) = verbs.split_last() else {
        return Ok(String::new());
    };
    let joined = if rest.is_empty() {
        (*last).to_owned()
    } else {
        format!("{} and {last}", rest.join(", "))
    };
    let runs = if capabilities
        .iter()
        .any(|capability| capability == "create" || capability == "send")
    {
        " Agents in them can read and change files on this computer."
    } else {
        ""
    };
    Ok(format!(
        "\n\nIt can also {joined} its own Nessa conversations.{runs} It never sees yours."
    ))
}

/// The action Cedar is asked for each request.
fn action_of(request: DesktopRequest) -> DesktopAction {
    match request {
        DesktopRequest::Notifications => DesktopAction::Notify,
        DesktopRequest::Tray => DesktopAction::ShowTray,
        DesktopRequest::LocalCode => DesktopAction::RunLocalCode,
    }
}

/// How the app runs, as its dialogs say it.
fn runs_sentence(manifest: &PackageManifest) -> String {
    match manifest.server().map(|server| server.runtime()) {
        None => "It opens as an app of its own, with no network access.".to_owned(),
        Some(runtime) => {
            let name = match runtime {
                ServerRuntime::Node => "Node.js",
                ServerRuntime::Bun => "Bun",
            };
            format!(
                "It opens as an app of its own, and runs its own program with {name} while it is open. That program can use this computer as you can: your files and the network."
            )
        }
    }
}

/// What installing lets the app do on this computer, as the Install dialog
/// says it: empty for an app that asks for nothing here.
fn desktop_sentence(requests: &BTreeSet<DesktopRequest>) -> String {
    let tray = if cfg!(target_os = "macos") {
        "keep an item in the menu bar"
    } else {
        "keep an item in the system tray"
    };
    let asked: Vec<&str> = requests
        .iter()
        .filter_map(|request| match request {
            DesktopRequest::Notifications => Some("show notifications"),
            DesktopRequest::Tray => Some(tray),
            DesktopRequest::LocalCode => None,
        })
        .collect();
    if asked.is_empty() {
        return String::new();
    }
    format!(
        "\n\nOn this computer it can {}. You can turn each off in Settings.",
        asked.join(" and ")
    )
}

/// Run `work` off the main thread: placing copies a binary, Open waits for
/// the app to start and Stop for it to end.
async fn blocking<T: Send + 'static>(
    deps: &HostDependencies,
    work: impl FnOnce(&InstalledApps) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let apps = installed(deps)?;
    tauri::async_runtime::spawn_blocking(move || work(&apps))
        .await
        .map_err(|error| format!("could not finish: {error}"))?
}

/// Write `app_id`'s launcher for the verified `package`.
#[tauri::command]
pub async fn installed_app_place(
    window: WebviewWindow,
    deps: State<'_, HostDependencies>,
    app_id: String,
    package: HandedPackage,
    digest: String,
) -> Result<(), String> {
    only_desktop(&window)?;
    blocking(&deps, move |apps| apps.place(&app_id, package, &digest)).await
}

/// Open `app_id` as an app of its own, or bring it forward; done once it runs.
#[tauri::command]
pub async fn installed_app_open(
    window: WebviewWindow,
    deps: State<'_, HostDependencies>,
    app_id: String,
    package: HandedPackage,
    digest: String,
) -> Result<(), String> {
    only_desktop(&window)?;
    blocking(&deps, move |apps| apps.open(&app_id, package, &digest)).await
}

/// End `app_id`'s process; nothing when it is not running.
#[tauri::command]
pub async fn installed_app_stop(
    window: WebviewWindow,
    deps: State<'_, HostDependencies>,
    app_id: String,
) -> Result<(), String> {
    only_desktop(&window)?;
    blocking(&deps, move |apps| apps.stop(&app_id)).await
}

/// Remove `app_id`'s launcher; it must have stopped.
#[tauri::command]
pub async fn installed_app_remove(
    window: WebviewWindow,
    deps: State<'_, HostDependencies>,
    app_id: String,
) -> Result<(), String> {
    only_desktop(&window)?;
    blocking(&deps, move |apps| apps.remove(&app_id)).await
}

/// Stop and remove every launcher whose app the gateway no longer lists.
#[tauri::command]
pub async fn installed_app_keep_only(
    window: WebviewWindow,
    deps: State<'_, HostDependencies>,
    app_ids: Vec<String>,
) -> Result<Vec<String>, String> {
    only_desktop(&window)?;
    blocking(&deps, move |apps| apps.keep_only(&app_ids)).await
}

/// Keep the credential the gateway issued `app_id` in its launcher.
#[tauri::command]
pub async fn installed_app_credential(
    window: WebviewWindow,
    deps: State<'_, HostDependencies>,
    app_id: String,
    credential: String,
    expires_at: Option<u64>,
) -> Result<(), String> {
    only_desktop(&window)?;
    blocking(&deps, move |apps| {
        apps.hand_credential(&app_id, credential, expires_at)
    })
    .await
}

/// Whether `app_id`'s launcher holds a credential that still works.
#[tauri::command]
pub async fn installed_app_has_credential(
    window: WebviewWindow,
    deps: State<'_, HostDependencies>,
    app_id: String,
) -> Result<bool, String> {
    only_desktop(&window)?;
    blocking(&deps, move |apps| Ok(apps.has_credential(&app_id))).await
}

/// What `app_id` asks for on this computer, and what is granted.
#[tauri::command]
pub async fn installed_app_grants(
    window: WebviewWindow,
    deps: State<'_, HostDependencies>,
    app_id: String,
) -> Result<GrantsView, String> {
    only_desktop(&window)?;
    blocking(&deps, move |apps| apps.grants(&app_id)).await
}

/// Grant `app_id` one thing it asks for on this computer, or take it away.
#[tauri::command]
pub async fn installed_app_set_grant(
    window: WebviewWindow,
    deps: State<'_, HostDependencies>,
    app_id: String,
    request: String,
    on: bool,
) -> Result<GrantsView, String> {
    only_desktop(&window)?;
    let consented = if on && request == DesktopRequest::LocalCode.as_str() {
        match installed(&deps)?.consent_to_local_code(&app_id).await? {
            Some(digest) => Some(digest),
            None => return blocking(&deps, move |apps| apps.grants(&app_id)).await,
        }
    } else {
        None
    };
    blocking(&deps, move |apps| {
        apps.set_grant(&app_id, &request, on, consented.as_deref())
    })
    .await
}

/// The apps running now.
#[tauri::command]
pub async fn installed_app_running(
    window: WebviewWindow,
    deps: State<'_, HostDependencies>,
) -> Result<Vec<String>, String> {
    only_desktop(&window)?;
    blocking(&deps, |apps| Ok(apps.running())).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_launchers::Layout;
    use nessa_app_package::{scaffold_inline_package, DECISIONS};
    use std::sync::Mutex;

    fn starter(app: &str) -> (HandedPackage, String) {
        starter_with(app, None)
    }

    fn starter_with(app: &str, server: Option<ServerRuntime>) -> (HandedPackage, String) {
        let inline = scaffold_inline_package(app.into(), "1.0.0".into(), server).unwrap();
        let digest = verify_inline_package(&inline).unwrap().digest();
        (
            HandedPackage {
                manifest: inline.manifest_base64,
                assets: inline
                    .assets
                    .into_iter()
                    .map(|asset| HandedAsset {
                        path: asset.path,
                        bytes: asset.bytes_base64,
                    })
                    .collect(),
            },
            digest,
        )
    }

    /// An app that asks for notifications and a tray item, as version `version`.
    fn asking(app: &str, version: &str) -> (HandedPackage, String) {
        use base64::Engine as _;
        use sha2::{Digest, Sha256};
        let page = b"<h1>asks</h1>".to_vec();
        let manifest = serde_json::to_vec(&serde_json::json!({
            "schemaVersion": 1, "appId": app, "packageVersion": version,
            "entrypoint": "index.html", "requestedCapabilities": [],
            "desktop": ["notifications", "tray"],
            "assets": [{"path": "index.html", "sizeBytes": page.len(),
                "sha256": hex_of(&Sha256::digest(&page))}],
        }))
        .unwrap();
        let encode = |bytes: &[u8]| base64::engine::general_purpose::STANDARD.encode(bytes);
        let handed = HandedPackage {
            manifest: encode(&manifest),
            assets: vec![HandedAsset {
                path: "index.html".into(),
                bytes: encode(&page),
            }],
        };
        let digest = hex_of(&Sha256::digest(&manifest));
        (handed, digest)
    }

    fn hex_of(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    #[test]
    fn install_grants_what_the_dialog_named_and_settings_can_take_it_back() {
        tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(install_grants_what_was_named());
    }

    async fn install_grants_what_was_named() {
        let (dir, system, apps) = host();
        let (package, digest) = asking("notes", "1.0.0");
        *system.answer.lock().unwrap() = Some(true);
        assert_eq!(
            apps.confirm("notes", package.clone(), &digest).await,
            Ok(true)
        );
        let asked = system.asked.lock().unwrap()[0].clone();
        assert!(
            asked.contains("show notifications and keep an item"),
            "{asked}"
        );

        apps.place("notes", package.clone(), &digest).unwrap();
        let both = GrantsView {
            requested: vec!["notifications", "tray"],
            granted: vec!["notifications", "tray"],
        };
        assert_eq!(apps.grants("notes").unwrap(), both);
        // The file the app's host reads says the same.
        let file = std::fs::read(dir.path().join("apps/notes/grants.json")).unwrap();
        assert_eq!(DesktopGrants::decode(&file).unwrap().digest(), digest);

        let view = apps
            .set_grant("notes", "notifications", false, None)
            .unwrap();
        assert_eq!(view.granted, ["tray"]);
        // Placing the same bytes again, as Open does, keeps the person's choice.
        apps.place("notes", package, &digest).unwrap();
        assert_eq!(apps.grants("notes").unwrap().granted, ["tray"]);
        assert_eq!(
            apps.set_grant("notes", "notifications", true, None)
                .unwrap(),
            both
        );
        assert!(apps.set_grant("notes", "camera", true, None).is_err());
    }

    #[test]
    fn bytes_nobody_pressed_install_for_here_are_granted_nothing() {
        let (_dir, _system, apps) = host();
        let (package, digest) = asking("notes", "1.0.0");
        apps.place("notes", package, &digest).unwrap();
        assert_eq!(
            apps.grants("notes").unwrap(),
            GrantsView {
                requested: vec!["notifications", "tray"],
                granted: vec![],
            }
        );
        // Turned on in Settings, then new bytes placed: those get nothing.
        apps.set_grant("notes", "tray", true, None).unwrap();
        let (newer, newer_digest) = asking("notes", "2.0.0");
        apps.place("notes", newer, &newer_digest).unwrap();
        assert!(apps.grants("notes").unwrap().granted.is_empty());
        // An app that asks for nothing cannot be granted anything.
        let (plain, plain_digest) = starter("todo");
        apps.place("todo", plain, &plain_digest).unwrap();
        assert!(apps.set_grant("todo", "tray", true, None).is_err());
        assert_eq!(apps.grants("todo").unwrap(), GrantsView::default());
    }

    #[test]
    fn every_grant_change_is_kept_with_why_and_who() {
        let kept = Arc::new(Kept::default());
        let (_dir, _system, apps) = host_kept(clock(), kept.clone());
        let (package, digest) = asking("notes", "1.0.0");
        place_installed(&apps, "notes", package.clone(), &digest);
        apps.set_grant("notes", "tray", false, None).unwrap();
        // The same bytes placed again change nothing, so nothing is kept.
        apps.place("notes", package, &digest).unwrap();
        let (newer, newer_digest) = asking("notes", "2.0.0");
        apps.place("notes", newer, &newer_digest).unwrap();
        // What its host decided outlives the launcher, carried through the
        // rebuild above.
        let line = b"{\"app\":\"notes\",\"action\":\"notify\",\"outcome\":\"allow\"}\n";
        std::fs::write(_dir.path().join("apps/notes").join(DECISIONS), line).unwrap();
        let (again, again_digest) = asking("notes", "3.0.0");
        apps.place("notes", again, &again_digest).unwrap();
        apps.remove("notes").unwrap();
        assert_eq!(
            *kept.decisions.lock().unwrap(),
            [("notes".to_owned(), line.to_vec())]
        );
        assert_eq!(
            kept.causes(),
            [
                (GrantCause::InstallDialog, vec!["notifications", "tray"]),
                (GrantCause::Settings, vec!["notifications"]),
                (GrantCause::NewBytes, vec![]),
                (GrantCause::NewBytes, vec![]),
                (GrantCause::Removed, vec![]),
            ]
        );
        let changes = kept.changes.lock().unwrap();
        assert_eq!(changes[2].before_digest.as_deref(), Some(digest.as_str()));
        assert_eq!(
            changes[2].after_digest.as_deref(),
            Some(newer_digest.as_str())
        );
        assert_eq!(changes[0].cause.initiator(), "person");
        assert_eq!(changes[2].cause.initiator(), "nessa");
    }

    #[test]
    fn a_grant_whose_record_is_not_kept_is_undone_and_a_revoke_stays() {
        let kept = Arc::new(Kept::default());
        let (_dir, _system, apps) = host_kept(clock(), kept.clone());
        let (package, digest) = asking("notes", "1.0.0");
        apps.place("notes", package, &digest).unwrap();
        apps.set_grant("notes", "tray", true, None).unwrap();
        kept.failing
            .store(true, std::sync::atomic::Ordering::Relaxed);
        assert!(apps
            .set_grant("notes", "notifications", true, None)
            .is_err());
        assert_eq!(apps.grants("notes").unwrap().granted, ["tray"]);
        assert!(apps.set_grant("notes", "tray", false, None).is_err());
        assert!(apps.grants("notes").unwrap().granted.is_empty());
        // Removed while nothing can be kept: it still goes, says so, and its
        // decisions wait aside until the audit takes them.
        let line = b"{\"app\":\"notes\",\"action\":\"notify\",\"outcome\":\"deny\"}\n";
        std::fs::write(_dir.path().join("apps/notes").join(DECISIONS), line).unwrap();
        assert!(apps.remove("notes").is_err());
        assert!(apps.grants("notes").unwrap().requested.is_empty());
        assert!(kept.decisions.lock().unwrap().is_empty());
        kept.failing
            .store(false, std::sync::atomic::Ordering::Relaxed);
        assert_eq!(apps.keep_only(&[]).unwrap(), Vec::<String>::new());
        assert_eq!(
            *kept.decisions.lock().unwrap(),
            [("notes".to_owned(), line.to_vec())]
        );
        apps.keep_only(&[]).unwrap();
        assert_eq!(kept.decisions.lock().unwrap().len(), 1);
    }

    #[test]
    fn an_app_runs_its_own_program_only_once_this_computer_said_yes() {
        tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(local_code_needs_a_yes());
    }

    async fn local_code_needs_a_yes() {
        let (dir, system, apps) = host();
        let (package, digest) = starter_with("notes", Some(ServerRuntime::Node));
        // Installed from another client: asks, granted nothing, no credential.
        apps.place("notes", package, &digest).unwrap();
        let view = apps.grants("notes").unwrap();
        assert_eq!(view.requested, ["localCode"]);
        assert!(view.granted.is_empty());
        assert!(apps
            .hand_credential("notes", "secret".into(), None)
            .is_err());
        // Turning it on needs the person's yes for these bytes.
        assert!(apps.set_grant("notes", "localCode", true, None).is_err());
        *system.answer.lock().unwrap() = Some(false);
        assert_eq!(apps.consent_to_local_code("notes").await, Ok(None));
        *system.answer.lock().unwrap() = Some(true);
        let consented = apps.consent_to_local_code("notes").await.unwrap();
        assert_eq!(consented.as_deref(), Some(digest.as_str()));
        let asked = system.asked.lock().unwrap().last().unwrap().clone();
        assert!(
            asked.starts_with("Let notes run its own program?"),
            "{asked}"
        );
        assert_eq!(
            apps.set_grant("notes", "localCode", true, consented.as_deref())
                .unwrap()
                .granted,
            ["localCode"]
        );
        apps.hand_credential("notes", "secret".into(), None)
            .unwrap();
        let kept = dir.path().join("apps/notes/credential.json");
        assert!(kept.exists());
        // Off: the credential goes with it.
        apps.set_grant("notes", "localCode", false, None).unwrap();
        assert!(!kept.exists());
        assert!(apps.hand_credential("notes", "again".into(), None).is_err());
        // A static app has no program to allow.
        let (plain, plain_digest) = starter("todo");
        apps.place("todo", plain, &plain_digest).unwrap();
        assert!(apps.consent_to_local_code("todo").await.is_err());
    }

    #[test]
    fn grants_survive_a_new_host_in_the_launcher() {
        let (dir, _system, apps) = host();
        let (package, digest) = asking("notes", "1.0.0");
        place_installed(&apps, "notes", package.clone(), &digest);
        std::fs::write(dir.path().join("nessa-app-host"), b"a newer host").unwrap();
        apps.place("notes", package, &digest).unwrap();
        assert_eq!(
            apps.grants("notes").unwrap().granted,
            ["notifications", "tray"]
        );
    }

    #[test]
    fn only_the_named_verified_package_passes() {
        let (package, digest) = starter("notes");
        assert_eq!(
            verify_handed("notes", package.clone(), &"0".repeat(64)).err(),
            Some(OpenRefusal::NotThePackageNamed)
        );
        assert_eq!(
            verify_handed("other", package.clone(), &digest).err(),
            Some(OpenRefusal::NotThePackageNamed)
        );
        let mut tampered = package.clone();
        let html = tampered
            .assets
            .iter_mut()
            .find(|asset| asset.path == "index.html")
            .unwrap();
        html.bytes = "PHA+dGFtcGVyZWQ8L3A+".into();
        assert_eq!(
            verify_handed("notes", tampered, &digest).err(),
            Some(OpenRefusal::Invalid)
        );
        assert_eq!(
            verify_handed("notes", package, &digest).unwrap().digest(),
            digest
        );
    }

    /// A dialog that answers as told, and a page that counts.
    #[derive(Default)]
    struct System {
        changes: Mutex<usize>,
        answer: Mutex<Option<bool>>,
        asked: Mutex<Vec<String>>,
    }

    impl AppSystem for System {
        fn ask(
            &self,
            _title: &str,
            question: String,
            _yes: &str,
            answer: Box<dyn FnOnce(bool) + Send>,
        ) {
            self.asked.lock().unwrap().push(question);
            // None is the person dismissing the dialog without answering.
            match *self.answer.lock().unwrap() {
                Some(yes) => answer(yes),
                None => drop(answer),
            }
        }
        fn changed(&self) {
            *self.changes.lock().unwrap() += 1;
        }
    }

    /// The time every test reads: 2026-11-28, as Unix seconds.
    const NOW: u64 = 1_795_852_800;

    struct Fixed(Option<u64>);

    impl WallClock for Fixed {
        fn now(&self) -> Option<u64> {
            self.0
        }
    }

    fn clock() -> Arc<dyn WallClock> {
        Arc::new(Fixed(Some(NOW)))
    }

    fn place() -> GatewayPlace {
        GatewayPlace {
            stage: "dev".into(),
            data_dir: Some(std::env::temp_dir().to_string_lossy().into_owned()),
            instance: None,
        }
    }

    /// Kept grant changes, or refused while `failing`.
    #[derive(Default)]
    struct Kept {
        changes: Mutex<Vec<GrantChange>>,
        decisions: Mutex<Vec<(String, Vec<u8>)>>,
        failing: std::sync::atomic::AtomicBool,
    }

    impl GrantAudit for Kept {
        fn record(&self, change: &GrantChange) -> Result<(), String> {
            if self.failing.load(std::sync::atomic::Ordering::Relaxed) {
                return Err("disk full".into());
            }
            self.changes.lock().unwrap().push(change.clone());
            Ok(())
        }
        fn keep_decisions(&self, app: &str, lines: &[u8]) -> Result<(), String> {
            if self.failing.load(std::sync::atomic::Ordering::Relaxed) {
                return Err("disk full".into());
            }
            self.decisions
                .lock()
                .unwrap()
                .push((app.to_owned(), lines.to_vec()));
            Ok(())
        }
    }

    impl Kept {
        fn causes(&self) -> Vec<(GrantCause, Vec<&'static str>)> {
            self.changes
                .lock()
                .unwrap()
                .iter()
                .map(|change| (change.cause, change.after.clone()))
                .collect()
        }
    }

    fn policy() -> Arc<dyn AppDesktopPolicyEvaluator> {
        Arc::new(CedarAppDesktopPolicy::new().unwrap())
    }

    /// Place `package` as the bytes its person pressed Install for here.
    fn place_installed(apps: &InstalledApps, app: &str, package: HandedPackage, digest: &str) {
        apps.approved
            .lock()
            .unwrap()
            .insert(app.into(), digest.into());
        apps.place(app, package, digest).unwrap();
    }

    fn host() -> (tempfile::TempDir, Arc<System>, InstalledApps) {
        host_at(clock())
    }

    fn host_at(clock: Arc<dyn WallClock>) -> (tempfile::TempDir, Arc<System>, InstalledApps) {
        host_kept(clock, Arc::new(Kept::default()))
    }

    fn host_kept(
        clock: Arc<dyn WallClock>,
        kept: Arc<Kept>,
    ) -> (tempfile::TempDir, Arc<System>, InstalledApps) {
        let dir = tempfile::tempdir().unwrap();
        let built = dir.path().join("nessa-app-host");
        std::fs::write(&built, b"host").unwrap();
        let launchers =
            AppLaunchers::new(Layout::Folder, dir.path().join("apps"), None, built, None);
        let system = Arc::new(System::default());
        let apps = InstalledApps::new(
            Arc::new(launchers),
            system.clone(),
            policy(),
            kept,
            place(),
            clock,
        );
        (dir, system, apps)
    }

    /// Real launchers whose `stop` never finishes in time.
    struct StopTimesOut(AppLaunchers);

    impl Launchers for StopTimesOut {
        fn place(&self, package: &VerifiedPackage) -> Result<(), String> {
            self.0.place(package)
        }
        fn launch(&self, app: &str) -> Result<(), String> {
            self.0.launch(app)
        }
        fn stop(&self, app: &str) -> Result<(), String> {
            Err(format!("{app} did not stop in time"))
        }
        fn remove(&self, app: &str) -> Result<(), String> {
            self.0.remove(app)
        }
        fn placed(&self) -> Vec<String> {
            self.0.placed()
        }
        fn running(&self) -> Vec<String> {
            self.0.running()
        }
        fn keep_credential(&self, app: &str, record: &[u8]) -> Result<(), String> {
            self.0.keep_credential(app, record)
        }
        fn credential(&self, app: &str) -> Option<Vec<u8>> {
            self.0.credential(app)
        }
        fn record(&self, app: &str) -> Option<VerifiedPackage> {
            self.0.record(app)
        }
        fn forget_credential(&self, app: &str) -> Result<(), String> {
            self.0.forget_credential(app)
        }
        fn keep_grants(&self, app: &str, grants: &[u8]) -> Result<(), String> {
            self.0.keep_grants(app, grants)
        }
        fn grants(&self, app: &str) -> Option<Vec<u8>> {
            self.0.grants(app)
        }
        fn set_aside_decisions(&self, app: &str) -> Result<(), String> {
            self.0.set_aside_decisions(app)
        }
        fn aside_decisions(&self) -> Result<Vec<(String, Vec<u8>)>, String> {
            self.0.aside_decisions()
        }
        fn forget_aside_decisions(&self, app: &str) -> Result<(), String> {
            self.0.forget_aside_decisions(app)
        }
    }

    #[test]
    fn turning_local_code_off_is_written_even_when_the_app_will_not_stop() {
        let (dir, system, apps) = host();
        let (package, digest) = starter_with("notes", Some(ServerRuntime::Node));
        apps.place("notes", package, &digest).unwrap();
        apps.set_grant("notes", "localCode", true, Some(&digest))
            .unwrap();
        apps.hand_credential("notes", "secret".into(), None)
            .unwrap();
        drop(apps);
        let launchers = AppLaunchers::new(
            Layout::Folder,
            dir.path().join("apps"),
            None,
            dir.path().join("nessa-app-host"),
            None,
        );
        let apps = InstalledApps::new(
            Arc::new(StopTimesOut(launchers)),
            system,
            policy(),
            Arc::new(Kept::default()),
            place(),
            clock(),
        );
        assert!(apps.set_grant("notes", "localCode", false, None).is_err());
        assert!(apps.grants("notes").unwrap().granted.is_empty());
        assert!(!dir.path().join("apps/notes/credential.json").exists());
        assert!(apps
            .set_grant("notes", "localCode", true, Some(&digest))
            .is_err());
    }

    #[test]
    fn install_is_yes_only_when_the_person_chooses_install() {
        tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(install_is_yes_only_on_install());
    }

    async fn install_is_yes_only_on_install() {
        let (_dir, system, apps) = host();
        let (package, digest) = starter("notes");
        *system.answer.lock().unwrap() = Some(true);
        assert_eq!(
            apps.confirm("notes", package.clone(), &digest).await,
            Ok(true)
        );
        let asked = system.asked.lock().unwrap()[0].clone();
        assert!(asked.contains(&digest[..12]), "{asked}");
        assert!(asked.starts_with("Install notes 1.0.0?"), "{asked}");
        assert!(asked.contains("with no network access."), "{asked}");
        *system.answer.lock().unwrap() = Some(false);
        assert_eq!(
            apps.confirm("notes", package.clone(), &digest).await,
            Ok(false)
        );
        // Dismissed, the dialog is a Cancel.
        *system.answer.lock().unwrap() = None;
        assert_eq!(
            apps.confirm("notes", package.clone(), &digest).await,
            Ok(false)
        );
        // Nothing is asked about bytes that are not the package named.
        assert!(apps
            .confirm("other", package.clone(), &digest)
            .await
            .is_err());
        assert!(apps
            .confirm("notes", package, &"0".repeat(64))
            .await
            .is_err());
        assert_eq!(system.asked.lock().unwrap().len(), 3);
    }

    #[test]
    fn the_dialog_names_what_an_app_may_do_and_nothing_unknown() {
        let asks = |names: &[&str]| {
            names
                .iter()
                .map(|name| (*name).to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(capability_sentence(&[]), Ok(String::new()));
        assert!(capability_sentence(&asks(&["list", "create", "send"]))
            .unwrap()
            .ends_with(
                "It can also list, start and send messages in its own Nessa conversations. Agents in them can read and change files on this computer. It never sees yours."
            ));
        assert!(capability_sentence(&asks(&["read"]))
            .unwrap()
            .ends_with("It can also read its own Nessa conversations. It never sees yours."));
        assert!(capability_sentence(&asks(&["everything"])).is_err());
        assert!(capability_sentence(&asks(&["read", "read"])).is_err());
    }

    #[test]
    fn a_clock_that_cannot_be_read_has_the_credential_issued_again() {
        let (_dir, _system, apps) = host_at(Arc::new(Fixed(None)));
        let (package, digest) = starter_with("notes", Some(ServerRuntime::Node));
        place_installed(&apps, "notes", package, &digest);
        apps.hand_credential("notes", "secret".into(), Some(NOW + 365 * 24 * 60 * 60))
            .unwrap();
        assert!(!apps.has_credential("notes"));
    }

    #[test]
    fn a_dynamic_app_says_it_runs_a_program_and_keeps_its_credential_private() {
        tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(a_dynamic_app_says_so());
        let (dir, _system, apps) = host();
        // No launcher, nowhere to keep it.
        assert!(apps
            .hand_credential("notes", "secret".into(), None)
            .is_err());
        let (package, digest) = starter_with("notes", Some(ServerRuntime::Node));
        place_installed(&apps, "notes", package.clone(), &digest);
        assert!(!apps.has_credential("notes"));
        // One that ends within a month is due a new one.
        let month = RENEW_BEFORE.as_secs();
        apps.hand_credential("notes", "soon".into(), Some(NOW + month))
            .unwrap();
        assert!(!apps.has_credential("notes"));
        apps.hand_credential("notes", "later".into(), Some(NOW + month + 1))
            .unwrap();
        assert!(apps.has_credential("notes"));
        apps.hand_credential("notes", "secret".into(), Some(NOW + 365 * 24 * 60 * 60))
            .unwrap();
        assert!(apps.has_credential("notes"));
        let kept = dir
            .path()
            .join("apps")
            .join("notes")
            .join("credential.json");
        let record = AppCredentialRecord::decode(&std::fs::read(&kept).unwrap()).unwrap();
        assert_eq!(record.credential, "secret");
        assert_eq!(record.stage, "dev");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&kept).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        // A newer one replaces it; one no server could read is refused.
        apps.hand_credential("notes", "newer".into(), None).unwrap();
        let record = AppCredentialRecord::decode(&std::fs::read(&kept).unwrap()).unwrap();
        assert_eq!(record.credential, "newer");
        assert!(apps.hand_credential("notes", "a\nb".into(), None).is_err());
        // Placed again with another host, the launcher keeps it.
        std::fs::write(dir.path().join("nessa-app-host"), b"a newer host").unwrap();
        apps.place("notes", package, &digest).unwrap();
        let record = AppCredentialRecord::decode(&std::fs::read(&kept).unwrap()).unwrap();
        assert_eq!(record.credential, "newer");
        // Placed again as a static app, it keeps none: nothing would use it.
        let (plain, plain_digest) = starter("notes");
        apps.place("notes", plain, &plain_digest).unwrap();
        assert!(!kept.exists());
        assert!(!apps.has_credential("notes"));
        assert!(!apps.has_credential("Not An App"));
    }

    async fn a_dynamic_app_says_so() {
        let (_dir, system, apps) = host();
        let (package, digest) = starter_with("notes", Some(ServerRuntime::Bun));
        *system.answer.lock().unwrap() = Some(true);
        assert_eq!(apps.confirm("notes", package, &digest).await, Ok(true));
        let asked = system.asked.lock().unwrap()[0].clone();
        assert!(
            asked.contains("runs its own program with Bun while it is open. That program can use this computer as you can: your files and the network."),
            "{asked}"
        );
        assert!(
            asked.contains(
                "It can also list, read, start and send messages in its own Nessa conversations."
            ),
            "{asked}"
        );
        assert!(!asked.contains("no network access"), "{asked}");
    }

    #[test]
    fn only_a_verified_package_gets_a_launcher() {
        let (dir, _system, apps) = host();
        let (package, digest) = starter("notes");
        assert!(apps
            .place("notes", package.clone(), &"0".repeat(64))
            .is_err());
        assert!(!dir.path().join("apps").join("notes").exists());
        apps.place("notes", package, &digest).unwrap();
        assert!(dir
            .path()
            .join("apps")
            .join("notes")
            .join("app.json")
            .is_file());
        apps.remove("notes").unwrap();
        assert!(!dir.path().join("apps").join("notes").exists());
        assert!(apps.remove("nessa").is_err(), "not an app identity");
    }

    /// Launchers kept in memory, which fail where told to.
    #[derive(Default)]
    struct Fake {
        placed: Mutex<Vec<String>>,
        running: Mutex<Vec<String>>,
        stuck: Mutex<Vec<String>>,
        fails_to_start: Mutex<bool>,
    }

    impl Launchers for Fake {
        fn place(&self, package: &VerifiedPackage) -> Result<(), String> {
            let app = package.manifest().app_id().as_str().to_owned();
            let mut placed = self.placed.lock().unwrap();
            if !placed.contains(&app) {
                placed.push(app);
                placed.sort();
            }
            Ok(())
        }
        fn launch(&self, app: &str) -> Result<(), String> {
            if *self.fails_to_start.lock().unwrap() {
                return Err(format!("{app} did not start"));
            }
            self.running.lock().unwrap().push(app.to_owned());
            Ok(())
        }
        fn stop(&self, app: &str) -> Result<(), String> {
            if self.stuck.lock().unwrap().iter().any(|stuck| stuck == app) {
                return Err(format!("{app} did not stop"));
            }
            self.running
                .lock()
                .unwrap()
                .retain(|running| running != app);
            Ok(())
        }
        fn remove(&self, app: &str) -> Result<(), String> {
            if self
                .running
                .lock()
                .unwrap()
                .iter()
                .any(|running| running == app)
            {
                return Err(format!("{app} is still open"));
            }
            self.placed.lock().unwrap().retain(|placed| placed != app);
            Ok(())
        }
        fn placed(&self) -> Vec<String> {
            self.placed.lock().unwrap().clone()
        }
        fn running(&self) -> Vec<String> {
            self.running.lock().unwrap().clone()
        }
        fn keep_credential(&self, _app: &str, _record: &[u8]) -> Result<(), String> {
            Ok(())
        }
        fn credential(&self, _app: &str) -> Option<Vec<u8>> {
            None
        }
        fn record(&self, _app: &str) -> Option<VerifiedPackage> {
            None
        }
        fn forget_credential(&self, _app: &str) -> Result<(), String> {
            Ok(())
        }
        fn keep_grants(&self, _app: &str, _grants: &[u8]) -> Result<(), String> {
            Ok(())
        }
        fn grants(&self, _app: &str) -> Option<Vec<u8>> {
            None
        }
        fn set_aside_decisions(&self, _app: &str) -> Result<(), String> {
            Ok(())
        }
        fn aside_decisions(&self) -> Result<Vec<(String, Vec<u8>)>, String> {
            Ok(Vec::new())
        }
        fn forget_aside_decisions(&self, _app: &str) -> Result<(), String> {
            Ok(())
        }
    }

    fn faked() -> (Arc<Fake>, Arc<System>, InstalledApps) {
        let launchers = Arc::new(Fake::default());
        let system = Arc::new(System::default());
        let apps = InstalledApps::new(
            launchers.clone(),
            system.clone(),
            policy(),
            Arc::new(Kept::default()),
            place(),
            clock(),
        );
        (launchers, system, apps)
    }

    #[test]
    fn launchers_the_gateway_no_longer_lists_are_stopped_and_removed() {
        let (launchers, system, apps) = faked();
        for app in ["calendar", "notes", "todo"] {
            let (package, digest) = starter(app);
            apps.place(app, package, &digest).unwrap();
        }
        let (package, digest) = starter("notes");
        apps.open("notes", package, &digest).unwrap();
        let before = *system.changes.lock().unwrap();

        // Uninstalled elsewhere, or halfway here: only calendar is installed.
        assert_eq!(
            apps.keep_only(&["calendar".to_owned()]).unwrap(),
            ["notes", "todo"]
        );
        assert_eq!(launchers.placed(), ["calendar"]);
        assert!(launchers.running().is_empty());
        assert!(*system.changes.lock().unwrap() > before);
        // Nothing more to remove is nothing.
        assert!(apps.keep_only(&["calendar".to_owned()]).unwrap().is_empty());
        assert!(apps.keep_only(&["Not An App".to_owned()]).is_err());
    }

    #[test]
    fn one_app_that_will_not_stop_leaves_the_others_removed() {
        let (launchers, _system, apps) = faked();
        for app in ["calendar", "notes", "todo"] {
            let (package, digest) = starter(app);
            apps.open(app, package, &digest).unwrap();
        }
        launchers.stuck.lock().unwrap().push("notes".to_owned());
        let refused = apps.keep_only(&[]).unwrap_err();
        assert!(refused.contains("notes did not stop"), "{refused}");
        assert_eq!(launchers.placed(), ["notes"]);
    }

    #[test]
    fn an_app_that_does_not_start_is_an_open_that_failed() {
        let (launchers, _system, apps) = faked();
        *launchers.fails_to_start.lock().unwrap() = true;
        let (package, digest) = starter("notes");
        let refused = apps.open("notes", package, &digest).unwrap_err();
        assert!(refused.contains("did not start"), "{refused}");
        assert!(apps.running().is_empty());
    }
}

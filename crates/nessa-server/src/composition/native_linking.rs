use super::linking_reserve::LinkingReserve;
use super::runtime_config::{
    NativeConfig, RuntimeConfig, TunnelSection, DEFAULT_NATIVE_LISTEN, SUPERSEDED_NATIVE_LISTEN,
};
use crate::core::self_restart::{RestartEnd, RestartReport, SelfRestart};
use crate::mcp_servers::application::StoreError;
use crate::timer::clock;
use nessa_conversation_local::mcp_servers::infrastructure::{ConfigJson, Published};
use nessa_device_pairing::application::{
    AccountDevices, AccountDevicesChoice, LinkingApply, LinkingAudit, LinkingAuditPhase,
    LinkingAuditRecord, LinkingCaller, LinkingChange, LinkingError, LinkingFollowed,
    LinkingFollowsSignIn, LinkingInitiator, LinkingRestart, LinkingSubject, LinkingSwitch,
    ListenMoved, NativeLinking, SavedTunnel, StillSignedIn, TunnelChange, TunnelReplaced,
    TunnelRequest, TunnelSnapshot,
};
use nessa_device_pairing::tunnel::application::{
    CloudflareTunnel, TunnelMode, TunnelProvider, TunnelSetting, TunnelToken,
    DEFAULT_TUNNEL_INGRESS,
};
use nessa_device_pairing::tunnel::infrastructure::files::TunnelFiles;
use nessa_protocol::relay::RelayAddress;
use nessa_telemetry::Run;
use serde_json::{Map, Value};
use std::{future::Future, net::SocketAddr, pin::Pin, sync::Arc, time::Duration};
use tokio::{net::TcpListener, sync::watch};

const ANSWER_GRACE: Duration = Duration::from_millis(250);

pub(super) struct ConfigLinking {
    config: Arc<ConfigJson>,
    audit: Arc<dyn LinkingAudit>,
    served: LinkingSwitch,
    account_devices: AccountDevicesChoice,
    reserve: Option<Arc<LinkingReserve>>,
    new_listen: SocketAddr,
    restart: Arc<SelfRestart>,
    tunnel_files: Option<TunnelFiles>,
    running_tunnel: watch::Receiver<Option<TunnelSetting>>,
    tasks: nessa_deployment::infrastructure::TermTasks,
}

#[derive(Clone)]
enum Change {
    Linking(bool),
    SignedIn(StillSignedIn),
    Tunnel(TunnelRequest),
    AccountDevices {
        request_id: String,
        devices: AccountDevices,
    },
}

impl Change {
    fn subject(&self) -> LinkingSubject {
        match self {
            Self::Linking(_) | Self::SignedIn(_) => LinkingSubject::Linking,
            Self::Tunnel(request) => LinkingSubject::Tunnel { mode: request.mode },
            Self::AccountDevices { request_id, .. } => LinkingSubject::AccountDevices {
                request_id: request_id.clone(),
            },
        }
    }
    fn enabled(&self) -> bool {
        match self {
            Self::Linking(enabled) => *enabled,
            Self::SignedIn(_) => true,
            Self::Tunnel(request) => request.enabled,
            Self::AccountDevices { devices, .. } => *devices == AccountDevices::Always,
        }
    }
}

impl ConfigLinking {
    pub(super) fn new(
        config: Arc<ConfigJson>,
        audit: Arc<dyn LinkingAudit>,
        served: LinkingSwitch,
        restart: Arc<SelfRestart>,
    ) -> Self {
        Self {
            config,
            audit,
            served,
            account_devices: AccountDevicesChoice::default(),
            reserve: None,
            new_listen: DEFAULT_NATIVE_LISTEN,
            restart,
            tunnel_files: None,
            running_tunnel: watch::channel(None).1,
            tasks: nessa_deployment::infrastructure::TermTasks::new(),
        }
    }

    pub(super) fn with_reserve(mut self, reserve: Option<Arc<LinkingReserve>>) -> Self {
        self.reserve = reserve;
        self
    }

    pub(super) fn with_account_devices(mut self, choice: AccountDevicesChoice) -> Self {
        self.account_devices = choice;
        self
    }

    #[cfg(test)]
    pub(super) fn on_address(mut self, new_listen: SocketAddr) -> Self {
        self.new_listen = new_listen;
        self
    }

    pub(super) fn with_tunnel(
        mut self,
        files: TunnelFiles,
        running: watch::Receiver<Option<TunnelSetting>>,
    ) -> Self {
        self.tunnel_files = Some(files);
        self.running_tunnel = running;
        self
    }

    fn running_tunnel(&self) -> Option<TunnelSetting> {
        self.running_tunnel.borrow().clone()
    }

    fn serves(&self, change: &Change) -> bool {
        match change {
            Change::Linking(_) | Change::SignedIn(_) => self.served.is_on(),
            Change::Tunnel(_) => self.running_tunnel.borrow().is_some(),
            Change::AccountDevices { .. } => self.account_devices.get() == AccountDevices::Always,
        }
    }

    async fn record(
        &self,
        operation_id: &str,
        initiator: &LinkingInitiator,
        change: &Change,
        phase: LinkingAuditPhase,
    ) -> Result<(), LinkingError> {
        let audit = self.audit.clone();
        let record = LinkingAuditRecord {
            operation_id: operation_id.to_owned(),
            initiator: initiator.clone(),
            subject: change.subject(),
            enabled: change.enabled(),
            running: self.serves(change),
            phase,
        };
        nessa_telemetry::blocking(move || audit.record(&record))
            .await
            .map_err(|_| LinkingError::AuditUnavailable)?
            .map_err(|_| LinkingError::AuditUnavailable)
    }

    async fn request(
        &self,
        initiator: &LinkingInitiator,
        change: &Change,
    ) -> Result<Saved, LinkingError> {
        let operation_id = uuid::Uuid::new_v4().to_string();
        self.record(
            &operation_id,
            initiator,
            change,
            LinkingAuditPhase::Requested,
        )
        .await?;
        self.change(&operation_id, initiator, change).await
    }

    async fn change(
        &self,
        operation_id: &str,
        initiator: &LinkingInitiator,
        change: &Change,
    ) -> Result<Saved, LinkingError> {
        let lock = self.config.lock().await.map_err(refusal);
        let saved = match (&lock, change) {
            (Ok(_), Change::Linking(enabled)) => self.save(*enabled, None).await,
            (Ok(_), Change::SignedIn(still)) => self.save(true, Some(still.clone())).await,
            (Ok(_), Change::Tunnel(request)) => self.save_tunnel(request).await,
            (Ok(_), Change::AccountDevices { devices, .. }) => {
                self.save_account_devices(*devices).await
            }
            (Err(error), _) => Err(*error),
        };
        let started = match saved {
            Ok(saved) => self.started(saved, change).await,
            Err(error) => Err(error),
        };
        let saved = match started {
            Ok(saved) => saved,
            Err(error) => {
                self.record(
                    operation_id,
                    initiator,
                    change,
                    LinkingAuditPhase::Refused(error),
                )
                .await?;
                return Err(error);
            }
        };
        if matches!(
            change,
            Change::AccountDevices {
                devices: AccountDevices::Ask,
                ..
            }
        ) {
            self.account_devices.set(AccountDevices::Ask);
        }
        let Saved {
            applies,
            written,
            moved,
            ref tunnel,
            ref relay_named,
            ..
        } = saved;
        let recorded = self
            .record(
                operation_id,
                initiator,
                change,
                LinkingAuditPhase::Applied {
                    applies,
                    written,
                    moved,
                    tunnel: tunnel.clone().map(Box::new),
                    relay_named: relay_named.clone(),
                },
            )
            .await;
        if recorded.is_err() && *initiator == LinkingInitiator::SignIn {
            self.unchoose().await;
        }
        let always = matches!(
            change,
            Change::AccountDevices {
                devices: AccountDevices::Always,
                ..
            }
        );
        if recorded.is_err() && always && self.account_devices.get() == AccountDevices::Ask {
            if let Err(error) = self.write_account_devices(AccountDevices::Ask).await {
                tracing::error!(?error, "an unrecorded choice for the account's devices could not be taken back from config.json");
            }
        }
        recorded?;
        if always {
            self.account_devices.set(AccountDevices::Always);
        }
        if saved.applies == LinkingApply::Restarting
            && self
                .restart
                .schedule(self.restart_report(operation_id, initiator, change))
        {
            let restart = self.restart.clone();
            self.tasks.spawn_future(async move {
                clock::sleep(ANSWER_GRACE).await;
                restart.request();
            });
        }
        Ok(saved)
    }

    async fn started(&self, mut saved: Saved, change: &Change) -> Result<Saved, LinkingError> {
        let still = match change {
            Change::SignedIn(still) => Some(still.clone()),
            _ => None,
        };
        let Some(socket) = saved.socket.take() else {
            return Ok(saved);
        };
        if self.start(socket, still).await {
            return Ok(saved);
        }
        if matches!(change, Change::SignedIn(_)) {
            self.unchoose().await;
            return Err(LinkingError::Unavailable);
        }
        saved.applies = LinkingApply::Restarting;
        Ok(saved)
    }

    async fn unchoose(&self) {
        let config = self.config.clone();
        let restored = nessa_telemetry::blocking(move || {
            let mut document = config.document()?;
            document.remove("native");
            config.publish(document)
        })
        .await;
        if !matches!(restored, Ok(Ok(_))) {
            tracing::error!(
                "linking turned on by the sign-in could not be taken back from config.json"
            );
        }
    }

    async fn start(&self, socket: TcpListener, still: Option<StillSignedIn>) -> bool {
        let Some(reserve) = self.reserve.clone() else {
            return false;
        };
        let (told, started) = tokio::sync::oneshot::channel();
        self.tasks.spawn_future(async move {
            let _ = told.send(reserve.start(socket, still).await);
        });
        started.await.unwrap_or(false)
    }

    fn restart_report(
        &self,
        operation_id: &str,
        initiator: &LinkingInitiator,
        change: &Change,
    ) -> RestartReport {
        let audit = self.audit.clone();
        let run = Run::here();
        let record = LinkingAuditRecord {
            operation_id: operation_id.to_owned(),
            initiator: initiator.clone(),
            subject: change.subject(),
            enabled: change.enabled(),
            running: self.serves(change),
            phase: LinkingAuditPhase::Requested,
        };
        Box::new(move |end| {
            let phase = LinkingAuditPhase::Restart(match end {
                RestartEnd::Exec => LinkingRestart::Exec,
                RestartEnd::ExecFailed => LinkingRestart::ExecFailed,
                RestartEnd::Cancelled => LinkingRestart::Cancelled,
            });
            run.within(|| {
                let record = LinkingAuditRecord {
                    phase,
                    ..record.clone()
                };
                if audit.record(&record).is_err() {
                    tracing::error!(?end, "the native linking restart could not be recorded");
                }
            });
        })
    }

    async fn save(
        &self,
        enabled: bool,
        still: Option<StillSignedIn>,
    ) -> Result<Saved, LinkingError> {
        if !self.restart.serving() {
            return Err(LinkingError::Busy);
        }
        let config = self.config.clone();
        let follows = still.is_some();
        let new_listen = self.new_listen;
        let Edited {
            document,
            native,
            listen,
            moved,
            relay_named,
        } = nessa_telemetry::blocking(move || {
            let document = config.document().map_err(refusal)?;
            if follows && chosen(&document) {
                return Err(LinkingError::Busy);
            }
            Ok(edit(document, enabled, new_listen))
        })
        .await
        .map_err(|_| LinkingError::Unavailable)??;
        let running = self.served.is_on();
        let socket = match listen {
            Some(address) if !running => Some(bindable(address).await?),
            _ => None,
        };
        let reserved = !running
            && self
                .reserve
                .as_ref()
                .is_some_and(|reserve| native.is_some_and(|native| reserve.serves(&native)));
        let applies = if enabled == running && moved.is_none() && relay_named.is_none() {
            LinkingApply::Unchanged
        } else if reserved {
            LinkingApply::Started
        } else if follows {
            return Err(LinkingError::Unavailable);
        } else {
            LinkingApply::Restarting
        };
        let socket = socket.filter(|_| reserved);
        let Some(document) = document else {
            return Ok(Saved {
                applies,
                written: false,
                moved,
                mode: None,
                tunnel: None,
                relay_named,
                socket,
            });
        };
        let config = self.config.clone();
        let published = nessa_telemetry::blocking(move || {
            if still.is_some_and(|still| !still()) {
                return Err(LinkingError::Unavailable);
            }
            config.publish(document).map_err(refusal)
        })
        .await
        .map_err(|_| LinkingError::Unavailable)??;
        if published == Published::NotDurable {
            tracing::warn!("native linking saved, but config.json's directory could not be synced");
        }
        Ok(Saved {
            applies,
            written: true,
            moved,
            mode: None,
            tunnel: None,
            relay_named,
            socket,
        })
    }

    async fn save_tunnel(&self, request: &TunnelRequest) -> Result<Saved, LinkingError> {
        if !self.restart.serving() {
            return Err(LinkingError::Busy);
        }
        let files = self.tunnel_files.clone().ok_or(LinkingError::Unavailable)?;
        let config = self.config.clone();
        let asked = request.clone();
        let reading = files.clone();
        let (edited, previous) = nessa_telemetry::blocking(move || {
            let document = config.document().map_err(refusal)?;
            let previous = saved_token(&reading);
            let edited = edit_tunnel(document, &asked, previous.clone())?;
            if let Some(document) = &edited.document {
                config.check(document).map_err(refusal)?;
            }
            Ok::<_, LinkingError>((edited, previous))
        })
        .await
        .map_err(|_| LinkingError::Unavailable)??;
        let running = self.running_tunnel();
        if let Some(setting) = &edited.setting {
            let held = running
                .as_ref()
                .is_some_and(|running| running.ingress == setting.ingress);
            if !held {
                bindable(setting.ingress).await?;
            }
        }
        let replaced_token = edited.token.is_some();
        if let Some(token) = edited.token {
            let writing = files.clone();
            nessa_telemetry::blocking(move || writing.write_token(&token))
                .await
                .map_err(|_| LinkingError::Unavailable)?
                .map_err(|_| LinkingError::Unavailable)?;
        }
        let applies = if edited.setting.as_ref().map(TunnelSetting::identity)
            == running.as_ref().map(TunnelSetting::identity)
        {
            LinkingApply::Unchanged
        } else {
            LinkingApply::Restarting
        };
        let written = match edited.document {
            Some(document) => {
                let config = self.config.clone();
                let published = nessa_telemetry::blocking(move || config.publish(document))
                    .await
                    .map_err(|_| LinkingError::Unavailable)
                    .and_then(|published| published.map_err(refusal));
                let published = match published {
                    Ok(published) => published,
                    Err(error) => {
                        if replaced_token {
                            restore_token(files, previous).await;
                        }
                        return Err(error);
                    }
                };
                if published == Published::NotDurable {
                    tracing::warn!(
                        "the tunnel saved, but config.json's directory could not be synced"
                    );
                }
                true
            }
            None => false,
        };
        Ok(Saved {
            applies,
            written,
            moved: None,
            mode: Some(edited.mode),
            tunnel: Some(edited.replaced),
            relay_named: None,
            socket: None,
        })
    }

    async fn save_account_devices(&self, devices: AccountDevices) -> Result<Saved, LinkingError> {
        if !self.restart.serving() {
            return Err(LinkingError::Busy);
        }
        let applies = if self.account_devices.get() == devices {
            LinkingApply::Unchanged
        } else {
            LinkingApply::Started
        };
        let written = self.write_account_devices(devices).await?;
        Ok(Saved {
            applies,
            written,
            moved: None,
            mode: None,
            tunnel: None,
            relay_named: None,
            socket: None,
        })
    }

    async fn write_account_devices(&self, devices: AccountDevices) -> Result<bool, LinkingError> {
        let config = self.config.clone();
        nessa_telemetry::blocking(move || {
            let mut document = config.document().map_err(refusal)?;
            if account_devices_of(&document) == devices {
                return Ok(false);
            }
            let Some(Value::Object(native)) = document.get_mut("native") else {
                return Err(LinkingError::LinkingOff);
            };
            let word = match devices {
                AccountDevices::Ask => "ask",
                AccountDevices::Always => "always",
            };
            native.insert(ACCOUNT_DEVICES.into(), word.into());
            if config.publish(document).map_err(refusal)? == Published::NotDurable {
                tracing::warn!(
                    "the choice for the account's devices saved, but config.json's directory could not be synced"
                );
            }
            Ok(true)
        })
        .await
        .map_err(|_| LinkingError::Unavailable)?
    }

    async fn read_tunnel(&self) -> Result<SavedTunnel, LinkingError> {
        let files = self.tunnel_files.clone().ok_or(LinkingError::Unavailable)?;
        let config = self.config.clone();
        nessa_telemetry::blocking(move || {
            let document = config.document().map_err(refusal)?;
            let section = saved_section(&document)?;
            let has_token = saved_token(&files).is_some();
            Ok(match section {
                Some(section) => SavedTunnel {
                    enabled: section.enabled,
                    mode: section.mode.into(),
                    hostname: section.hostname,
                    has_token,
                    ingress: section.ingress.unwrap_or(DEFAULT_TUNNEL_INGRESS),
                },
                None => SavedTunnel {
                    enabled: false,
                    mode: TunnelMode::Quick,
                    hostname: None,
                    has_token,
                    ingress: DEFAULT_TUNNEL_INGRESS,
                },
            })
        })
        .await
        .map_err(|_| LinkingError::Unavailable)?
    }
}

fn saved_token(files: &TunnelFiles) -> Option<TunnelToken> {
    files.read_token().unwrap_or_else(|error| {
        tracing::warn!(%error, "the saved tunnel token cannot be read; it is taken as none");
        None
    })
}

type Answer<'a, T> = Pin<Box<dyn Future<Output = Result<T, LinkingError>> + Send + 'a>>;

impl NativeLinking for ConfigLinking {
    fn set(&self, caller: LinkingCaller, enabled: bool) -> Answer<'_, LinkingChange> {
        Box::pin(async move {
            let initiator = LinkingInitiator::Caller(caller.clone());
            let applies = self
                .request(&initiator, &Change::Linking(enabled))
                .await?
                .applies;
            tracing::info!(
                enabled,
                ?applies,
                principal = %caller.principal_id,
                "native linking changed from Settings"
            );
            Ok(LinkingChange { enabled, applies })
        })
    }

    fn set_tunnel(
        &self,
        caller: LinkingCaller,
        request: TunnelRequest,
    ) -> Answer<'_, TunnelChange> {
        Box::pin(async move {
            let enabled = request.enabled;
            let initiator = LinkingInitiator::Caller(caller.clone());
            let saved = self.request(&initiator, &Change::Tunnel(request)).await?;
            let mode = saved.mode.unwrap_or(TunnelMode::Quick);
            tracing::info!(
                enabled,
                mode = mode.as_str(),
                applies = ?saved.applies,
                principal = %caller.principal_id,
                "the tunnel changed from Settings"
            );
            Ok(TunnelChange {
                enabled,
                mode,
                applies: saved.applies,
            })
        })
    }

    fn account_devices(&self) -> AccountDevices {
        self.account_devices.get()
    }

    fn set_account_devices(
        &self,
        caller: LinkingCaller,
        request_id: String,
        devices: AccountDevices,
    ) -> Answer<'_, AccountDevices> {
        Box::pin(async move {
            let principal = caller.principal_id.clone();
            self.request(
                &LinkingInitiator::Caller(caller),
                &Change::AccountDevices {
                    request_id,
                    devices,
                },
            )
            .await?;
            tracing::info!(?devices, %principal, "the choice for the account's devices changed");
            Ok(devices)
        })
    }

    fn tunnel(&self) -> Answer<'_, SavedTunnel> {
        Box::pin(self.read_tunnel())
    }
}

const ACCOUNT_DEVICES: &str = "accountDevices";

pub(super) fn account_devices_of(document: &Map<String, Value>) -> AccountDevices {
    let saved = document
        .get("native")
        .and_then(|native| native.get(ACCOUNT_DEVICES));
    if saved.and_then(Value::as_str) == Some("always") {
        AccountDevices::Always
    } else {
        AccountDevices::Ask
    }
}

impl LinkingFollowsSignIn for ConfigLinking {
    fn signed_in(&self, still: StillSignedIn) -> Answer<'_, LinkingFollowed> {
        Box::pin(async move {
            let config = self.config.clone();
            let document = nessa_telemetry::blocking(move || config.document())
                .await
                .map_err(|_| LinkingError::Unavailable)?
                .map_err(refusal)?;
            let can_start = match &self.reserve {
                Some(reserve) => reserve.can_start().await,
                None => false,
            };
            if self.served.is_on() || !can_start || chosen(&document) {
                return Ok(LinkingFollowed::Left);
            }
            self.request(&LinkingInitiator::SignIn, &Change::SignedIn(still))
                .await?;
            tracing::info!("device linking turned on with the sign-in to Nessa Cloud");
            Ok(LinkingFollowed::TurnedOn)
        })
    }
}

fn refusal(error: StoreError) -> LinkingError {
    match error {
        StoreError::Busy => LinkingError::Busy,
        _ => LinkingError::Unavailable,
    }
}

struct Edited {
    document: Option<Map<String, Value>>,
    native: Option<NativeConfig>,
    listen: Option<SocketAddr>,
    moved: Option<ListenMoved>,
    relay_named: Option<RelayAddress>,
}

struct Saved {
    applies: LinkingApply,
    written: bool,
    moved: Option<ListenMoved>,
    mode: Option<TunnelMode>,
    tunnel: Option<TunnelReplaced>,
    relay_named: Option<RelayAddress>,
    socket: Option<TcpListener>,
}

struct EditedTunnel {
    document: Option<Map<String, Value>>,
    setting: Option<TunnelSetting>,
    mode: TunnelMode,
    token: Option<TunnelToken>,
    replaced: TunnelReplaced,
}

async fn restore_token(files: TunnelFiles, previous: Option<TunnelToken>) {
    let restored = nessa_telemetry::blocking(move || match previous {
        Some(token) => files.write_token(&token),
        None => files.remove_token(),
    })
    .await;
    if !matches!(restored, Ok(Ok(()))) {
        tracing::error!(
            "the tunnel's section could not be saved and its earlier token could not be put back"
        );
    }
}

fn saved_section(document: &Map<String, Value>) -> Result<Option<TunnelSection>, LinkingError> {
    document
        .get("native")
        .and_then(|native| native.get("tunnel"))
        .filter(|tunnel| !tunnel.is_null())
        .map(|tunnel| serde_json::from_value(tunnel.clone()).map_err(|_| LinkingError::Unavailable))
        .transpose()
}

fn edit_tunnel(
    mut document: Map<String, Value>,
    request: &TunnelRequest,
    saved_token: Option<TunnelToken>,
) -> Result<EditedTunnel, LinkingError> {
    let linking_on = document
        .get("native")
        .filter(|native| native.is_object())
        .is_some_and(|native| native.get("enabled") != Some(&Value::Bool(false)));
    let saved = saved_section(&document)?;
    let mode = request
        .mode
        .or(saved.as_ref().map(|section| section.mode.into()))
        .unwrap_or(TunnelMode::Quick);
    let hostname = request
        .hostname
        .clone()
        .or_else(|| saved.as_ref().and_then(|section| section.hostname.clone()));
    let ingress = saved
        .as_ref()
        .and_then(|section| section.ingress)
        .unwrap_or(DEFAULT_TUNNEL_INGRESS);
    let token = request.token.clone().or_else(|| saved_token.clone());
    let replaced = TunnelReplaced {
        before: saved.as_ref().map(|section| TunnelSnapshot {
            enabled: section.enabled,
            mode: section.mode.into(),
            hostname: section
                .hostname
                .as_ref()
                .map(|address| address.as_str().to_owned()),
            token: saved_token.as_ref().map(TunnelToken::fingerprint),
        }),
        after: TunnelSnapshot {
            enabled: request.enabled,
            mode,
            hostname: hostname.as_ref().map(|address| address.as_str().to_owned()),
            token: token.as_ref().map(TunnelToken::fingerprint),
        },
    };
    if mode == TunnelMode::Named && hostname.is_none() {
        return Err(LinkingError::TunnelIncomplete);
    }
    let setting = if request.enabled {
        if !linking_on {
            return Err(LinkingError::LinkingOff);
        }
        let tunnel = match (mode, hostname, token) {
            (TunnelMode::Quick, _, _) => CloudflareTunnel::Quick,
            (TunnelMode::Named, Some(address), Some(token)) => {
                CloudflareTunnel::Named { address, token }
            }
            (TunnelMode::Named, _, _) => return Err(LinkingError::TunnelIncomplete),
        };
        Some(TunnelSetting {
            ingress,
            provider: TunnelProvider::Cloudflare(tunnel),
        })
    } else {
        None
    };
    let existing = document
        .get("native")
        .and_then(|native| native.get("tunnel"))
        .filter(|tunnel| !tunnel.is_null())
        .cloned();
    let mut section = existing
        .as_ref()
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    if request.enabled {
        section.remove("enabled");
    } else {
        section.insert("enabled".into(), Value::Bool(false));
    }
    section.insert("provider".into(), Value::String("cloudflare".into()));
    section.insert("mode".into(), Value::String(mode.as_str().into()));
    if let Some(hostname) = &request.hostname {
        section.insert("hostname".into(), Value::String(hostname.as_str().into()));
    }
    let section = Value::Object(section);
    let publish = existing.as_ref() != Some(&section) && (request.enabled || existing.is_some());
    if publish {
        if let Some(native) = document.get_mut("native").and_then(Value::as_object_mut) {
            native.insert("tunnel".into(), section);
        }
    }
    Ok(EditedTunnel {
        document: publish.then_some(document),
        setting,
        mode,
        token: request
            .token
            .clone()
            .filter(|token| Some(token) != saved_token.as_ref()),
        replaced,
    })
}

fn chosen(document: &Map<String, Value>) -> bool {
    document
        .get("native")
        .is_some_and(|native| !native.is_null())
}

fn native_of(document: &Map<String, Value>) -> Option<NativeConfig> {
    let bytes = serde_json::to_vec(document).ok()?;
    RuntimeConfig::parse(&bytes).ok()?.native
}

pub(super) fn when_turned_on(config: &ConfigJson, new_listen: SocketAddr) -> Option<NativeConfig> {
    edit(config.document().ok()?, true, new_listen)
        .native
        .filter(|native| native.tunnel.is_none())
}

fn edit(mut document: Map<String, Value>, enabled: bool, new_listen: SocketAddr) -> Edited {
    let first = !chosen(&document);
    let native = document
        .get_mut("native")
        .filter(|native| !native.is_null());
    let saved_on = native
        .as_ref()
        .is_some_and(|native| native.get("enabled") != Some(&Value::Bool(false)));
    let mut native = native;
    let mut moved = None;
    let mut relay_named = None;
    if let Some(section) = native
        .as_deref_mut()
        .and_then(Value::as_object_mut)
        .filter(|_| enabled)
    {
        let old = section
            .get("listenAddress")
            .and_then(Value::as_str)
            .and_then(|address| address.parse::<SocketAddr>().ok());
        if old == Some(SUPERSEDED_NATIVE_LISTEN) {
            section.insert(
                "listenAddress".into(),
                Value::String(DEFAULT_NATIVE_LISTEN.to_string()),
            );
            moved = Some(ListenMoved {
                from: SUPERSEDED_NATIVE_LISTEN,
                to: DEFAULT_NATIVE_LISTEN,
            });
        }
        if !section.contains_key("relay") {
            let relay = RelayAddress::default_hosted();
            section.insert("relay".into(), Value::String(relay.as_str().to_owned()));
            relay_named = Some(relay);
        }
    }
    let changed = first || saved_on != enabled || moved.is_some() || relay_named.is_some();
    if changed {
        match (native, enabled) {
            (Some(Value::Object(section)), true) => {
                section.remove("enabled");
            }
            (Some(Value::Object(section)), false) => {
                section.insert("enabled".into(), Value::Bool(false));
            }
            (_, false) => {
                document.insert(
                    "native".into(),
                    serde_json::json!({
                        "enabled": false,
                        "listenAddress": new_listen.to_string(),
                    }),
                );
            }
            (_, true) => {
                let relay = RelayAddress::default_hosted();
                document.insert(
                    "native".into(),
                    serde_json::json!({
                        "listenAddress": new_listen.to_string(),
                        "relay": relay.as_str(),
                    }),
                );
                relay_named = Some(relay);
            }
        }
    }
    let listen = enabled
        .then(|| {
            document
                .get("native")?
                .get("listenAddress")?
                .as_str()?
                .parse()
                .ok()
        })
        .flatten();
    let native = enabled.then(|| native_of(&document)).flatten();
    Edited {
        document: changed.then_some(document),
        native,
        listen,
        moved,
        relay_named,
    }
}

async fn bindable(address: SocketAddr) -> Result<TcpListener, LinkingError> {
    match TcpListener::bind(address).await {
        Ok(socket) => Ok(socket),
        Err(error) => {
            tracing::warn!(%address, %error, "native linking was not turned on: its address cannot be bound");
            Err(LinkingError::AddressInUse)
        }
    }
}

#[cfg(test)]
#[path = "../../tests/composition/native_linking.rs"]
mod tests;

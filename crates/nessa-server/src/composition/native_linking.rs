use super::linking_reserve::LinkingReserve;
use super::runtime_config::{
    NativeConfig, RuntimeConfig, TunnelSection, DEFAULT_NATIVE_LISTEN, SUPERSEDED_NATIVE_LISTEN,
};
use crate::core::self_restart::{RestartEnd, RestartReport, SelfRestart};
use crate::mcp_servers::application::StoreError;
use crate::timer::clock;
use nessa_conversation_local::mcp_servers::infrastructure::{ConfigJson, Published};
use nessa_device_pairing::application::{
    LinkingApply, LinkingAudit, LinkingAuditPhase, LinkingAuditRecord, LinkingCaller,
    LinkingChange, LinkingError, LinkingFollowed, LinkingFollowsSignIn, LinkingInitiator,
    LinkingRestart, LinkingSubject, LinkingSwitch, ListenMoved, NativeLinking, SavedTunnel,
    TunnelChange, TunnelReplaced, TunnelRequest, TunnelSnapshot,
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
    reserve: Option<Arc<LinkingReserve>>,
    restart: Arc<SelfRestart>,
    tunnel_files: Option<TunnelFiles>,
    running_tunnel: watch::Receiver<Option<TunnelSetting>>,
    tasks: nessa_deployment::infrastructure::TermTasks,
}

#[derive(Clone)]
enum Change {
    Linking(bool),
    Tunnel(TunnelRequest),
}

impl Change {
    fn subject(&self) -> LinkingSubject {
        match self {
            Self::Linking(_) => LinkingSubject::Linking,
            Self::Tunnel(request) => LinkingSubject::Tunnel { mode: request.mode },
        }
    }
    fn enabled(&self) -> bool {
        match self {
            Self::Linking(enabled) => *enabled,
            Self::Tunnel(request) => request.enabled,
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
            reserve: None,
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
            Change::Linking(_) => self.served.is_on(),
            Change::Tunnel(_) => self.running_tunnel.borrow().is_some(),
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
            (Ok(_), Change::Linking(enabled)) => self.save(*enabled, initiator).await,
            (Ok(_), Change::Tunnel(request)) => self.save_tunnel(request).await,
            (Err(error), _) => Err(*error),
        };
        let started = match saved {
            Ok(saved) => self.started(saved, initiator).await,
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
        let Saved {
            applies,
            written,
            moved,
            ref tunnel,
            ref relay_named,
            ..
        } = saved;
        self.record(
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
        .await?;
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

    async fn started(
        &self,
        mut saved: Saved,
        initiator: &LinkingInitiator,
    ) -> Result<Saved, LinkingError> {
        let Some(socket) = saved.socket.take() else {
            return Ok(saved);
        };
        if self.start(socket).await {
            return Ok(saved);
        }
        if *initiator == LinkingInitiator::SignIn {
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
            tracing::error!("linking could not start and its section could not be taken back");
        }
    }

    async fn start(&self, socket: TcpListener) -> bool {
        let Some(reserve) = self.reserve.clone() else {
            return false;
        };
        let (told, started) = tokio::sync::oneshot::channel();
        self.tasks.spawn_future(async move {
            let _ = told.send(reserve.start(socket).await);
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
        initiator: &LinkingInitiator,
    ) -> Result<Saved, LinkingError> {
        if !self.restart.serving() {
            return Err(LinkingError::Busy);
        }
        let config = self.config.clone();
        let follows = *initiator == LinkingInitiator::SignIn;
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
            Ok(edit(document, enabled))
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
        let published = nessa_telemetry::blocking(move || config.publish(document))
            .await
            .map_err(|_| LinkingError::Unavailable)?
            .map_err(refusal)?;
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

    fn tunnel(&self) -> Answer<'_, SavedTunnel> {
        Box::pin(self.read_tunnel())
    }
}

impl LinkingFollowsSignIn for ConfigLinking {
    fn signed_in(&self) -> Answer<'_, LinkingFollowed> {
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
            self.request(&LinkingInitiator::SignIn, &Change::Linking(true))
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

pub(super) fn when_turned_on(config: &ConfigJson) -> Option<NativeConfig> {
    edit(config.document().ok()?, true)
        .native
        .filter(|native| native.tunnel.is_none())
}

fn edit(mut document: Map<String, Value>, enabled: bool) -> Edited {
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
    let changed = saved_on != enabled || moved.is_some() || relay_named.is_some();
    if changed {
        match (native, enabled) {
            (Some(Value::Object(section)), true) => {
                section.remove("enabled");
            }
            (Some(Value::Object(section)), false) => {
                section.insert("enabled".into(), Value::Bool(false));
            }
            (_, false) => {}
            (_, true) => {
                let relay = RelayAddress::default_hosted();
                document.insert(
                    "native".into(),
                    serde_json::json!({
                        "listenAddress": DEFAULT_NATIVE_LISTEN.to_string(),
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
    let publish = changed && (enabled || document.get("native").is_some_and(|n| !n.is_null()));
    Edited {
        document: publish.then_some(document),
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
mod tests {
    use super::*;
    use crate::composition::runtime_config::{RuntimeConfig, MAX_CONFIG_BYTES};
    use crate::mcp_servers::application::StoreLock;
    use nessa_conversation_local::mcp_servers::infrastructure::{ConfigCheck, ConfigFiles};
    use nessa_device_pairing::application::LinkingAuditUnavailable;
    use nessa_protocol::relay::DEFAULT_NATIVE_RELAY;
    use nessa_sdk::clock::RuntimeClock;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Files {
        bytes: Mutex<Option<Vec<u8>>>,
        held: bool,
        failing: std::sync::atomic::AtomicBool,
    }
    impl ConfigFiles for Files {
        fn read(&self, _limit: usize) -> std::io::Result<Option<Vec<u8>>> {
            Ok(self.bytes.lock().unwrap().clone())
        }
        fn publish(&self, bytes: &[u8]) -> std::io::Result<Published> {
            if self.failing.load(std::sync::atomic::Ordering::SeqCst) {
                return Err(std::io::ErrorKind::StorageFull.into());
            }
            *self.bytes.lock().unwrap() = Some(bytes.to_vec());
            Ok(Published::Durable)
        }
        fn try_lock(&self) -> std::io::Result<Option<StoreLock>> {
            Ok((!self.held).then(|| Box::new(()) as StoreLock))
        }
    }

    #[derive(Default)]
    struct Audit {
        records: Mutex<Vec<LinkingAuditPhase>>,
        subjects: Mutex<Vec<LinkingSubject>>,
        runs: Mutex<Vec<nessa_telemetry::RunId>>,
        initiators: Mutex<Vec<LinkingInitiator>>,
        refuse: Option<fn(&LinkingAuditPhase) -> bool>,
    }
    impl LinkingAudit for Audit {
        fn record(&self, record: &LinkingAuditRecord) -> Result<(), LinkingAuditUnavailable> {
            if self.refuse.is_some_and(|refuse| refuse(&record.phase)) {
                return Err(LinkingAuditUnavailable);
            }
            self.initiators
                .lock()
                .unwrap()
                .push(record.initiator.clone());
            self.records.lock().unwrap().push(record.phase.clone());
            self.subjects.lock().unwrap().push(record.subject.clone());
            self.runs.lock().unwrap().push(Run::here().id());
            Ok(())
        }
    }

    fn caller() -> LinkingCaller {
        LinkingCaller {
            organization_id: "org".into(),
            principal_id: "owner".into(),
            credential_id: "panel".into(),
        }
    }

    fn files(json: Option<&str>) -> Arc<Files> {
        Arc::new(Files {
            bytes: Mutex::new(json.map(|text| text.as_bytes().to_vec())),
            held: false,
            failing: Default::default(),
        })
    }

    fn native(files: &Files) -> Option<Value> {
        let bytes = files.bytes.lock().unwrap().clone()?;
        let document: Value = serde_json::from_slice(&bytes).unwrap();
        document.get("native").cloned()
    }

    struct Linking {
        linking: ConfigLinking,
        restart: Arc<SelfRestart>,
        audit: Arc<Audit>,
    }

    fn linking_with(files: Arc<Files>, running: bool, audit: Audit) -> Linking {
        let restart = Arc::new(SelfRestart::default());
        let audit = Arc::new(audit);
        let config = Arc::new(ConfigJson::new(
            files,
            ConfigCheck {
                limit: MAX_CONFIG_BYTES,
                parses: Box::new(|bytes| RuntimeConfig::parse(bytes).is_ok()),
            },
            Arc::new(RuntimeClock::new()),
        ));
        Linking {
            linking: ConfigLinking::new(
                config,
                audit.clone(),
                LinkingSwitch::new(running),
                restart.clone(),
            ),
            restart,
            audit,
        }
    }

    fn linking(files: Arc<Files>, running: bool) -> Linking {
        linking_with(files, running, Audit::default())
    }

    impl Linking {
        async fn set(&self, enabled: bool) -> Result<LinkingChange, LinkingError> {
            self.linking.set(caller(), enabled).await
        }
        fn records(&self) -> Vec<LinkingAuditPhase> {
            self.audit.records.lock().unwrap().clone()
        }
    }

    fn free_port() -> u16 {
        std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port()
    }

    fn off_at(address: &str) -> String {
        format!(r#"{{"native":{{"enabled":false,"listenAddress":"{address}"}}}}"#)
    }

    #[tokio::test]
    async fn on_names_the_default_address_and_relay_and_keeps_the_rest() {
        let files = files(Some(r#"{"session":{"handshakeTimeoutMs":1000}}"#));
        let linking = linking(files.clone(), true);
        assert_eq!(
            linking.set(true).await,
            Ok(LinkingChange {
                enabled: true,
                applies: LinkingApply::Restarting
            })
        );
        assert_eq!(
            native(&files),
            Some(serde_json::json!({
                "listenAddress": "0.0.0.0:47650",
                "relay": DEFAULT_NATIVE_RELAY,
            }))
        );
        let bytes = files.bytes.lock().unwrap().clone().unwrap();
        let parsed = RuntimeConfig::parse(&bytes).unwrap();
        assert!(parsed.session().is_ok());
        assert_eq!(
            parsed.native.unwrap().relay.unwrap().as_str(),
            DEFAULT_NATIVE_RELAY
        );
        assert_eq!(
            linking.records(),
            [
                LinkingAuditPhase::Requested,
                LinkingAuditPhase::Applied {
                    applies: LinkingApply::Restarting,
                    written: true,
                    moved: None,
                    tunnel: None,
                    relay_named: Some(RelayAddress::default_hosted()),
                }
            ]
        );
    }

    #[tokio::test]
    async fn turning_on_restarts_once_the_answer_had_its_grace() {
        let address = format!("127.0.0.1:{}", free_port());
        let files = files(Some(&off_at(&address)));
        let linking = linking(files.clone(), false);
        let started = tokio::time::Instant::now();
        assert_eq!(
            linking.set(true).await.unwrap().applies,
            LinkingApply::Restarting
        );
        assert!(!linking.restart.restarts(), "held until the answer is out");
        tokio::time::timeout(Duration::from_secs(2), linking.restart.requested())
            .await
            .expect("the restart is asked for after the answer's grace");
        assert!(started.elapsed() >= ANSWER_GRACE);
        assert_eq!(
            native(&files),
            Some(serde_json::json!({
                "listenAddress": address,
                "relay": DEFAULT_NATIVE_RELAY,
            }))
        );
        assert_eq!(
            linking.records(),
            [
                LinkingAuditPhase::Requested,
                LinkingAuditPhase::Applied {
                    applies: LinkingApply::Restarting,
                    written: true,
                    moved: None,
                    tunnel: None,
                    relay_named: Some(RelayAddress::default_hosted()),
                }
            ]
        );
    }

    #[tokio::test]
    async fn off_keeps_the_addresses_and_on_finds_them_again() {
        let address = format!("127.0.0.1:{}", free_port());
        let files = files(Some(&format!(
            r#"{{"native":{{"listenAddress":"{address}","relay":"192.0.2.1:9"}}}}"#
        )));
        let running = linking(files.clone(), true);
        assert_eq!(
            running.set(false).await.unwrap().applies,
            LinkingApply::Restarting
        );
        assert_eq!(
            native(&files),
            Some(serde_json::json!({
                "enabled": false, "listenAddress": address, "relay": "192.0.2.1:9"
            }))
        );
        let bytes = files.bytes.lock().unwrap().clone().unwrap();
        assert!(RuntimeConfig::parse(&bytes).unwrap().native.is_none());
        let stopped = linking(files.clone(), false);
        assert_eq!(
            stopped.set(true).await.unwrap().applies,
            LinkingApply::Restarting
        );
        assert_eq!(
            native(&files),
            Some(serde_json::json!({ "listenAddress": address, "relay": "192.0.2.1:9" }))
        );
    }

    #[tokio::test]
    async fn on_replaces_the_old_loopback_default_and_keeps_any_other_address() {
        let files = files(Some(r#"{"native":{"listenAddress":"127.0.0.1:47650"}}"#));
        let linking = linking(files.clone(), true);
        assert_eq!(
            linking.set(true).await.unwrap().applies,
            LinkingApply::Restarting
        );
        assert_eq!(
            native(&files),
            Some(serde_json::json!({
                "listenAddress": "0.0.0.0:47650",
                "relay": DEFAULT_NATIVE_RELAY,
            }))
        );
        assert_eq!(
            linking.records().last(),
            Some(&LinkingAuditPhase::Applied {
                applies: LinkingApply::Restarting,
                written: true,
                moved: Some(ListenMoved {
                    from: SUPERSEDED_NATIVE_LISTEN,
                    to: DEFAULT_NATIVE_LISTEN,
                }),
                tunnel: None,
                relay_named: Some(RelayAddress::default_hosted()),
            })
        );
        let files = self::files(Some(&off_at("127.0.0.1:47651")));
        let linking = self::linking(files.clone(), true);
        assert_eq!(
            linking.set(true).await.unwrap().applies,
            LinkingApply::Restarting
        );
        assert_eq!(
            linking.records().last(),
            Some(&LinkingAuditPhase::Applied {
                applies: LinkingApply::Restarting,
                written: true,
                moved: None,
                tunnel: None,
                relay_named: Some(RelayAddress::default_hosted()),
            })
        );
        assert_eq!(
            native(&files),
            Some(serde_json::json!({
                "listenAddress": "127.0.0.1:47651",
                "relay": DEFAULT_NATIVE_RELAY,
            }))
        );
        let files = self::files(Some(
            r#"{"native":{"enabled":false,"listenAddress":"127.0.0.1:47651","relay":null}}"#,
        ));
        let linking = self::linking(files.clone(), true);
        assert_eq!(
            linking.set(true).await.unwrap().applies,
            LinkingApply::Unchanged
        );
        assert_eq!(
            linking.records().last(),
            Some(&LinkingAuditPhase::Applied {
                applies: LinkingApply::Unchanged,
                written: true,
                moved: None,
                tunnel: None,
                relay_named: None,
            })
        );
        assert_eq!(
            native(&files),
            Some(serde_json::json!({
                "listenAddress": "127.0.0.1:47651",
                "relay": null,
            }))
        );
        let bytes = files.bytes.lock().unwrap().clone().unwrap();
        assert_eq!(
            RuntimeConfig::parse(&bytes).unwrap().native.unwrap().relay,
            None
        );
        let files = self::files(Some(r#"{"native":{"listenAddress":"127.0.0.1:47651"}}"#));
        let linking = self::linking(files.clone(), true);
        assert_eq!(
            linking.set(true).await.unwrap().applies,
            LinkingApply::Restarting
        );
        assert_eq!(
            native(&files),
            Some(serde_json::json!({
                "listenAddress": "127.0.0.1:47651",
                "relay": DEFAULT_NATIVE_RELAY,
            }))
        );
    }

    #[tokio::test]
    async fn a_value_the_running_gateway_has_restarts_nothing() {
        let files = files(None);
        let linking = linking(files.clone(), false);
        assert_eq!(
            linking.set(false).await.unwrap(),
            LinkingChange {
                enabled: false,
                applies: LinkingApply::Unchanged
            }
        );
        assert_eq!(*files.bytes.lock().unwrap(), None, "nothing was written");
        tokio::time::sleep(ANSWER_GRACE * 2).await;
        assert!(linking.restart.serving(), "nothing was scheduled");
    }

    #[tokio::test]
    async fn a_change_while_a_restart_is_held_or_the_gateway_stops_is_busy() {
        let address = format!("127.0.0.1:{}", free_port());
        let files = files(Some(&off_at(&address)));
        let linking = linking(files.clone(), false);
        assert_eq!(
            linking.set(true).await.unwrap().applies,
            LinkingApply::Restarting
        );
        assert_eq!(linking.set(false).await, Err(LinkingError::Busy));
        assert_eq!(
            native(&files),
            Some(serde_json::json!({
                "listenAddress": address,
                "relay": DEFAULT_NATIVE_RELAY,
            }))
        );
        assert_eq!(
            linking.records().last(),
            Some(&LinkingAuditPhase::Refused(LinkingError::Busy))
        );

        let stopping = linking_with(files.clone(), true, Audit::default());
        stopping.restart.stop();
        assert_eq!(stopping.set(false).await, Err(LinkingError::Busy));
        assert!(native(&files).unwrap().get("enabled").is_none());
    }

    #[tokio::test]
    async fn an_address_this_machine_cannot_bind_saves_nothing() {
        let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let written = off_at(&taken.local_addr().unwrap().to_string());
        let files = files(Some(&written));
        let linking = linking(files.clone(), false);
        assert_eq!(linking.set(true).await, Err(LinkingError::AddressInUse));
        assert_eq!(
            files.bytes.lock().unwrap().as_deref(),
            Some(written.as_bytes())
        );
        assert!(linking.restart.serving());
        assert_eq!(
            linking.records(),
            [
                LinkingAuditPhase::Requested,
                LinkingAuditPhase::Refused(LinkingError::AddressInUse)
            ]
        );
    }

    #[tokio::test]
    async fn a_file_that_does_not_parse_or_a_held_lock_is_refused() {
        let broken = files(Some(r#"{"native":{"listenAddress":"localhost:1"}}"#));
        let linking_broken = linking(broken.clone(), false);
        assert_eq!(
            linking_broken.set(true).await,
            Err(LinkingError::Unavailable)
        );
        assert_eq!(
            linking_broken.records().last(),
            Some(&LinkingAuditPhase::Refused(LinkingError::Unavailable))
        );
        let held = Arc::new(Files {
            bytes: Mutex::new(None),
            held: true,
            failing: Default::default(),
        });
        let linking_held = linking(held, false);
        assert_eq!(linking_held.set(true).await, Err(LinkingError::Busy));
        assert_eq!(
            linking_held.records().last(),
            Some(&LinkingAuditPhase::Refused(LinkingError::Busy))
        );
    }

    #[tokio::test]
    async fn a_requested_record_not_kept_changes_nothing() {
        let address = format!("127.0.0.1:{}", free_port());
        let written = off_at(&address);
        let files = files(Some(&written));
        let linking = linking_with(
            files.clone(),
            false,
            Audit {
                refuse: Some(|phase| *phase == LinkingAuditPhase::Requested),
                ..Audit::default()
            },
        );
        assert_eq!(linking.set(true).await, Err(LinkingError::AuditUnavailable));
        assert_eq!(
            files.bytes.lock().unwrap().as_deref(),
            Some(written.as_bytes())
        );
        assert!(linking.restart.serving());
    }

    #[tokio::test]
    async fn an_outcome_not_kept_leaves_the_change_for_the_next_start() {
        let address = format!("127.0.0.1:{}", free_port());
        let files = files(Some(&off_at(&address)));
        let linking = linking_with(
            files.clone(),
            false,
            Audit {
                refuse: Some(|phase| matches!(phase, LinkingAuditPhase::Applied { .. })),
                ..Audit::default()
            },
        );
        assert_eq!(linking.set(true).await, Err(LinkingError::AuditUnavailable));
        assert_eq!(
            native(&files),
            Some(serde_json::json!({
                "listenAddress": address,
                "relay": DEFAULT_NATIVE_RELAY,
            }))
        );
        tokio::time::sleep(ANSWER_GRACE * 2).await;
        assert!(linking.restart.serving(), "nothing restarts unrecorded");
    }

    #[tokio::test]
    async fn the_restart_s_end_is_recorded_with_the_change() {
        let address = format!("127.0.0.1:{}", free_port());
        let files = files(Some(&off_at(&address)));
        let linking = linking(files, false);
        let run = Run::of_work("test");
        run.carry(linking.set(true)).await.unwrap();
        linking.restart.finish(RestartEnd::Exec);
        assert_eq!(
            linking.records().last(),
            Some(&LinkingAuditPhase::Restart(LinkingRestart::Exec))
        );
        assert_eq!(*linking.audit.runs.lock().unwrap(), [run.id(); 3]);
    }

    #[tokio::test]
    async fn a_file_already_on_is_still_bound_before_a_restart() {
        let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let written = format!(
            r#"{{"native":{{"listenAddress":"{}","relay":"{DEFAULT_NATIVE_RELAY}"}}}}"#,
            taken.local_addr().unwrap()
        );
        let files = files(Some(&written));
        let linking = linking(files.clone(), false);
        assert_eq!(linking.set(true).await, Err(LinkingError::AddressInUse));
        assert!(linking.restart.serving());
        drop(taken);
        let linking = super::tests::linking(files, false);
        assert_eq!(
            linking.set(true).await,
            Ok(LinkingChange {
                enabled: true,
                applies: LinkingApply::Restarting
            })
        );
        assert_eq!(
            linking.records().last(),
            Some(&LinkingAuditPhase::Applied {
                applies: LinkingApply::Restarting,
                written: false,
                moved: None,
                tunnel: None,
                relay_named: None,
            })
        );
    }

    fn tunnel_linking(
        files: Arc<Files>,
        namespace: &std::path::Path,
        running: Option<TunnelSetting>,
    ) -> Linking {
        let Linking {
            linking,
            restart,
            audit,
        } = linking(files, true);
        Linking {
            linking: linking.with_tunnel(TunnelFiles::new(namespace), watch::channel(running).1),
            restart,
            audit,
        }
    }

    fn request(enabled: bool, mode: Option<TunnelMode>) -> TunnelRequest {
        TunnelRequest {
            enabled,
            mode,
            hostname: None,
            token: None,
        }
    }

    fn address(text: &str) -> nessa_protocol::tunnel::TunnelAddress {
        nessa_protocol::tunnel::TunnelAddress::try_from(text.to_owned()).unwrap()
    }

    fn linking_on_with_ingress() -> (String, SocketAddr) {
        let ingress: SocketAddr = format!("127.0.0.1:{}", free_port()).parse().unwrap();
        (
            format!(
                r#"{{"native":{{"listenAddress":"0.0.0.0:47650","tunnel":{{"enabled":false,"ingress":"{ingress}"}}}}}}"#
            ),
            ingress,
        )
    }

    fn tunnel_section(files: &Files) -> Value {
        native(files).unwrap()["tunnel"].clone()
    }

    #[tokio::test]
    async fn a_quick_tunnel_turned_on_is_saved_and_restarts() {
        let namespace = tempfile::tempdir().unwrap();
        let (written, ingress) = linking_on_with_ingress();
        let files = files(Some(&written));
        let linking = tunnel_linking(files.clone(), namespace.path(), None);
        assert_eq!(
            linking
                .linking
                .set_tunnel(caller(), request(true, None))
                .await,
            Ok(TunnelChange {
                enabled: true,
                mode: TunnelMode::Quick,
                applies: LinkingApply::Restarting
            })
        );
        assert_eq!(
            tunnel_section(&files),
            serde_json::json!({ "ingress": ingress.to_string(), "provider": "cloudflare", "mode": "quick" })
        );
        let bytes = files.bytes.lock().unwrap().clone().unwrap();
        assert!(RuntimeConfig::parse(&bytes).is_ok());
        assert!(!linking.restart.serving(), "a restart is held");
        assert_eq!(
            linking.records(),
            [
                LinkingAuditPhase::Requested,
                LinkingAuditPhase::Applied {
                    applies: LinkingApply::Restarting,
                    written: true,
                    moved: None,
                    tunnel: Some(Box::new(TunnelReplaced {
                        before: Some(TunnelSnapshot {
                            enabled: false,
                            mode: TunnelMode::Quick,
                            hostname: None,
                            token: None,
                        }),
                        after: TunnelSnapshot {
                            enabled: true,
                            mode: TunnelMode::Quick,
                            hostname: None,
                            token: None,
                        },
                    })),
                    relay_named: None,
                }
            ]
        );
    }

    #[tokio::test]
    async fn the_tunnel_this_run_serves_saved_again_restarts_nothing() {
        let namespace = tempfile::tempdir().unwrap();
        let (written, ingress) = linking_on_with_ingress();
        let files = files(Some(&written));
        let running = TunnelSetting {
            ingress,
            provider: TunnelProvider::Cloudflare(CloudflareTunnel::Quick),
        };
        let _held = std::net::TcpListener::bind(ingress).unwrap();
        let linking = tunnel_linking(files.clone(), namespace.path(), Some(running));
        let change = linking
            .linking
            .set_tunnel(caller(), request(true, Some(TunnelMode::Quick)))
            .await
            .unwrap();
        assert_eq!(change.applies, LinkingApply::Unchanged);
        assert!(linking.restart.serving());
    }

    #[tokio::test]
    async fn the_same_tunnel_saved_after_its_ingress_failed_is_tried_again() {
        let namespace = tempfile::tempdir().unwrap();
        let (written, ingress) = linking_on_with_ingress();
        let files = files(Some(&written));
        let (running, serves) = watch::channel(Some(TunnelSetting {
            ingress,
            provider: TunnelProvider::Cloudflare(CloudflareTunnel::Quick),
        }));
        let Linking {
            linking, restart, ..
        } = linking(files.clone(), true);
        let linking = linking.with_tunnel(TunnelFiles::new(namespace.path()), serves);
        running.send_replace(None);
        let change = linking
            .set_tunnel(caller(), request(true, Some(TunnelMode::Quick)))
            .await
            .unwrap();
        assert_eq!(change.applies, LinkingApply::Restarting);
        assert!(!restart.serving(), "a restart is held");
    }

    #[tokio::test]
    async fn the_tunnel_needs_linking_on() {
        let namespace = tempfile::tempdir().unwrap();
        let files = files(Some(&off_at("0.0.0.0:47650")));
        let linking = tunnel_linking(files.clone(), namespace.path(), None);
        assert_eq!(
            linking
                .linking
                .set_tunnel(caller(), request(true, None))
                .await,
            Err(LinkingError::LinkingOff)
        );
        assert_eq!(native(&files).unwrap().get("tunnel"), None, "nothing saved");
        assert_eq!(
            linking.records(),
            [
                LinkingAuditPhase::Requested,
                LinkingAuditPhase::Refused(LinkingError::LinkingOff)
            ]
        );
    }

    #[tokio::test]
    async fn a_named_tunnel_needs_a_hostname_and_a_token_and_keeps_its_token_private() {
        use std::os::unix::fs::PermissionsExt;
        let namespace = tempfile::tempdir().unwrap();
        let (written, _) = linking_on_with_ingress();
        let files = files(Some(&written));
        let linking = tunnel_linking(files.clone(), namespace.path(), None);
        let named = TunnelRequest {
            hostname: Some(address("https://gateway.example.com")),
            ..request(true, Some(TunnelMode::Named))
        };
        assert_eq!(
            linking.linking.set_tunnel(caller(), named.clone()).await,
            Err(LinkingError::TunnelIncomplete),
            "no token given or saved"
        );
        let token = TunnelToken::new("eyJ0b2tlbiI6InNlY3JldCJ9".into()).unwrap();
        let change = linking
            .linking
            .set_tunnel(
                caller(),
                TunnelRequest {
                    token: Some(token.clone()),
                    ..named
                },
            )
            .await
            .unwrap();
        assert_eq!(change.mode, TunnelMode::Named);
        let section = tunnel_section(&files);
        assert_eq!(section["hostname"], "https://gateway.example.com");
        let config = String::from_utf8(files.bytes.lock().unwrap().clone().unwrap()).unwrap();
        assert!(!config.contains("secret") && !config.contains(token.expose()));
        let kept = TunnelFiles::new(namespace.path());
        assert_eq!(kept.read_token().unwrap(), Some(token));
        let mode = std::fs::metadata(kept.token_path())
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o077, 0);
    }

    #[tokio::test]
    async fn a_rotated_token_is_kept_in_the_audit_by_fingerprint_only() {
        let namespace = tempfile::tempdir().unwrap();
        let (written, _) = linking_on_with_ingress();
        let files = files(Some(&written));
        let first = TunnelToken::new("first-secret".into()).unwrap();
        let second = TunnelToken::new("second-secret".into()).unwrap();
        tunnel_linking(files.clone(), namespace.path(), None)
            .linking
            .set_tunnel(
                caller(),
                TunnelRequest {
                    hostname: Some(address("https://gateway.example.com")),
                    token: Some(first.clone()),
                    ..request(true, Some(TunnelMode::Named))
                },
            )
            .await
            .unwrap();
        let linking = tunnel_linking(files.clone(), namespace.path(), None);
        linking
            .linking
            .set_tunnel(
                caller(),
                TunnelRequest {
                    token: Some(second.clone()),
                    ..request(true, None)
                },
            )
            .await
            .unwrap();
        let named = |token: &TunnelToken| TunnelSnapshot {
            enabled: true,
            mode: TunnelMode::Named,
            hostname: Some("https://gateway.example.com".into()),
            token: Some(token.fingerprint()),
        };
        assert_eq!(
            linking.records().last(),
            Some(&LinkingAuditPhase::Applied {
                applies: LinkingApply::Restarting,
                written: false,
                moved: None,
                tunnel: Some(Box::new(TunnelReplaced {
                    before: Some(named(&first)),
                    after: named(&second),
                })),
                relay_named: None,
            })
        );
        assert_ne!(first.fingerprint(), second.fingerprint());
        assert!(!first.fingerprint().contains("secret"));
    }

    #[tokio::test]
    async fn a_section_that_cannot_be_saved_puts_the_earlier_token_back() {
        let namespace = tempfile::tempdir().unwrap();
        let (written, _) = linking_on_with_ingress();
        let files = files(Some(&written));
        let first = TunnelToken::new("first".into()).unwrap();
        tunnel_linking(files.clone(), namespace.path(), None)
            .linking
            .set_tunnel(
                caller(),
                TunnelRequest {
                    hostname: Some(address("https://old.example.com")),
                    token: Some(first.clone()),
                    ..request(true, Some(TunnelMode::Named))
                },
            )
            .await
            .unwrap();
        let saved = files.bytes.lock().unwrap().clone();
        files
            .failing
            .store(true, std::sync::atomic::Ordering::SeqCst);
        let linking = tunnel_linking(files.clone(), namespace.path(), None);
        assert_eq!(
            linking
                .linking
                .set_tunnel(
                    caller(),
                    TunnelRequest {
                        hostname: Some(address("https://new.example.com")),
                        token: Some(TunnelToken::new("second".into()).unwrap()),
                        ..request(true, None)
                    },
                )
                .await,
            Err(LinkingError::Unavailable)
        );
        assert_eq!(
            *files.bytes.lock().unwrap(),
            saved,
            "the section is as it was"
        );
        assert_eq!(
            TunnelFiles::new(namespace.path()).read_token().unwrap(),
            Some(first),
            "and so is its token"
        );
    }

    #[tokio::test]
    async fn the_saved_tunnel_reads_back_without_its_token_and_off_keeps_it() {
        let namespace = tempfile::tempdir().unwrap();
        let (written, ingress) = linking_on_with_ingress();
        let files = files(Some(&written));
        let linking = tunnel_linking(files.clone(), namespace.path(), None);
        linking
            .linking
            .set_tunnel(
                caller(),
                TunnelRequest {
                    hostname: Some(address("https://gateway.example.com")),
                    token: Some(TunnelToken::new("token".into()).unwrap()),
                    ..request(true, Some(TunnelMode::Named))
                },
            )
            .await
            .unwrap();
        let linking = tunnel_linking(files.clone(), namespace.path(), None);
        linking
            .linking
            .set_tunnel(caller(), request(false, None))
            .await
            .unwrap();
        assert_eq!(
            linking.linking.tunnel().await,
            Ok(SavedTunnel {
                enabled: false,
                mode: TunnelMode::Named,
                hostname: Some(address("https://gateway.example.com")),
                has_token: true,
                ingress,
            })
        );
        assert_eq!(tunnel_section(&files)["enabled"], false);
    }

    #[tokio::test]
    async fn a_token_that_cannot_be_read_is_taken_as_none_and_saved_over() {
        use std::os::unix::fs::PermissionsExt;
        let namespace = tempfile::tempdir().unwrap();
        let (written, _) = linking_on_with_ingress();
        let files = files(Some(&written));
        let kept = TunnelFiles::new(namespace.path());
        kept.write_token(&TunnelToken::new("old".into()).unwrap())
            .unwrap();
        std::fs::set_permissions(kept.token_path(), std::fs::Permissions::from_mode(0o644))
            .unwrap();
        let linking = tunnel_linking(files.clone(), namespace.path(), None);
        assert!(!linking.linking.tunnel().await.unwrap().has_token);
        assert_eq!(
            linking
                .linking
                .set_tunnel(
                    caller(),
                    TunnelRequest {
                        hostname: Some(address("https://gateway.example.com")),
                        ..request(true, Some(TunnelMode::Named))
                    },
                )
                .await
                .map(|_| ()),
            Err(LinkingError::TunnelIncomplete),
            "a token it cannot read is no token"
        );
        let token = TunnelToken::new("new".into()).unwrap();
        linking
            .linking
            .set_tunnel(
                caller(),
                TunnelRequest {
                    hostname: Some(address("https://gateway.example.com")),
                    token: Some(token.clone()),
                    ..request(true, Some(TunnelMode::Named))
                },
            )
            .await
            .unwrap();
        assert_eq!(kept.read_token().unwrap(), Some(token));
    }

    #[tokio::test]
    async fn a_named_tunnel_turned_off_still_needs_its_hostname() {
        let namespace = tempfile::tempdir().unwrap();
        let (written, _) = linking_on_with_ingress();
        let files = files(Some(&written));
        let linking = tunnel_linking(files.clone(), namespace.path(), None);
        assert_eq!(
            linking
                .linking
                .set_tunnel(
                    caller(),
                    TunnelRequest {
                        token: Some(TunnelToken::new("token".into()).unwrap()),
                        ..request(false, Some(TunnelMode::Named))
                    },
                )
                .await
                .map(|_| ()),
            Err(LinkingError::TunnelIncomplete)
        );
        assert!(TunnelFiles::new(namespace.path())
            .read_token()
            .unwrap()
            .is_none());
    }

    #[tokio::test]
    async fn an_ingress_this_machine_cannot_bind_is_refused_before_saving() {
        let namespace = tempfile::tempdir().unwrap();
        let (written, ingress) = linking_on_with_ingress();
        let _taken = std::net::TcpListener::bind(ingress).unwrap();
        let files = files(Some(&written));
        let linking = tunnel_linking(files.clone(), namespace.path(), None);
        assert_eq!(
            linking
                .linking
                .set_tunnel(caller(), request(true, None))
                .await,
            Err(LinkingError::AddressInUse)
        );
        assert_eq!(tunnel_section(&files)["enabled"], false, "nothing saved");
    }

    #[tokio::test]
    async fn off_with_no_tunnel_saved_writes_nothing() {
        let namespace = tempfile::tempdir().unwrap();
        let files = files(Some(r#"{"native":{"listenAddress":"0.0.0.0:47650"}}"#));
        let linking = tunnel_linking(files.clone(), namespace.path(), None);
        let change = linking
            .linking
            .set_tunnel(caller(), request(false, None))
            .await
            .unwrap();
        assert_eq!(change.applies, LinkingApply::Unchanged);
        assert_eq!(native(&files).unwrap().get("tunnel"), None);
    }
}

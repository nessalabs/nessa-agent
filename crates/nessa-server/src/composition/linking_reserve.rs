use super::native_pairing::{self, PreparedNative, RunningNative};
use super::runtime_config::NativeConfig;
use crate::devices::application::Devices;
use crate::product::ProductRouteState;
use nessa_device_pairing::application::{LinkingSwitch, StillSignedIn};
use nessa_protocol::clock::Clock as MonotonicClock;
use std::{io::ErrorKind, sync::Arc};
use tokio::{
    net::TcpListener,
    sync::{watch, Mutex, Notify},
};

type NativeFailure = watch::Sender<Option<ErrorKind>>;

pub(super) struct Held {
    pub(super) prepared: PreparedNative,
    pub(super) clock: Arc<dyn MonotonicClock>,
    pub(super) product: ProductRouteState,
    pub(super) devices: Arc<Devices>,
    pub(super) failure: NativeFailure,
}

enum Stage {
    Composing,
    Held(Box<Held>),
    Running(Box<RunningNative>),
    Failed { _failure: NativeFailure },
    Closed,
}

pub(super) struct LinkingReserve {
    config: NativeConfig,
    served: LinkingSwitch,
    stage: Mutex<Stage>,
    composed: Notify,
}

impl LinkingReserve {
    pub(super) fn new(config: NativeConfig, served: LinkingSwitch) -> Self {
        Self {
            config,
            served,
            stage: Mutex::new(Stage::Composing),
            composed: Notify::new(),
        }
    }

    pub(super) fn serves(&self, config: &NativeConfig) -> bool {
        self.config == *config
    }

    pub(super) async fn hold(&self, held: Held) {
        *self.stage.lock().await = Stage::Held(Box::new(held));
        self.composed.notify_one();
    }

    pub(super) async fn can_start(&self) -> bool {
        matches!(*self.stage.lock().await, Stage::Composing | Stage::Held(_))
    }

    pub(super) async fn start(&self, socket: TcpListener, still: Option<StillSignedIn>) -> bool {
        let mut stage = self.stage.lock().await;
        while matches!(*stage, Stage::Composing) {
            drop(stage);
            self.composed.notified().await;
            stage = self.stage.lock().await;
        }
        if still.is_some_and(|still| !still()) {
            return false;
        }
        let held = match std::mem::replace(&mut *stage, Stage::Closed) {
            Stage::Held(held) => *held,
            other => {
                *stage = other;
                return false;
            }
        };
        let prepared = held.prepared.on_socket(socket);
        match native_pairing::bind(prepared, held.clock, held.product).await {
            Ok(bound) => {
                tracing::info!(
                    native_listen_addr = %bound.local_address(),
                    "native pairing started in the running gateway"
                );
                held.devices.listening(bound.local_address());
                let bound = bound
                    .with_announcer(nessa_device_pairing::infrastructure::platform_announcer());
                *stage = Stage::Running(Box::new(native_pairing::start(bound, held.failure)));
                self.served.turn_on();
                true
            }
            Err(error) => {
                tracing::error!(%error, "native pairing could not start in the running gateway");
                *stage = Stage::Failed {
                    _failure: held.failure,
                };
                false
            }
        }
    }

    pub(super) async fn close(&self) -> Option<RunningNative> {
        let stage = std::mem::replace(&mut *self.stage.lock().await, Stage::Closed);
        self.composed.notify_one();
        match stage {
            Stage::Running(running) => Some(*running),
            _ => None,
        }
    }
}

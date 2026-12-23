//! The gateway's admission: one capacity pool per lane, and the stage types
//! a request passes on its way to a handler.
//!
//! Which lane a method waits in is the manifest's (`lane` in
//! `protocol/product/manifest.json`, generated as [`ProductMethod::lane`]);
//! how many permits a lane holds is [`OperationalLimits`]'s. Nothing else
//! names a lane for a method.
//!
//! ```text
//! frame ──decode──▶ Request ──Admission::admit──▶ Admitted ──authorize──▶ Authorized ──▶ handler
//! ```
//!
//! A request is admitted to its lane before it is authorized: taking a
//! permit is a cheap local check, and a burst refused for capacity never
//! reaches the policy. Each stage's value is made only by that stage, so a
//! handler, which takes [`Authorized`], cannot be reached by a frame that was
//! not admitted and authorized. A method an area answers goes from `Admitted`
//! to `nessa_gateway_frame::WayIn` instead (`areas`), whose handlers take a
//! `Caller` only the way in can make.

use std::sync::Arc;

use nessa_product_values::ProductLane;
use nessa_protocol::product::generated::ProductMethod;
use nessa_protocol::protocol::RequestFrame;
use nessa_sdk::domain::agent_execution::executions::Initiation;
use tokio::sync::Semaphore;

use super::operational_limits::OperationalLimits;
use nessa_attachments::application::HeldReads;
use nessa_changes::application::ChangesService;
use nessa_gateway_frame::{LaneSizes, Lanes, Place};

#[derive(Clone)]
pub struct Admission(Lanes);

impl Admission {
    pub fn new(limits: OperationalLimits) -> Self {
        Self(Lanes::new(LaneSizes {
            requests: limits.requests(),
            controls: limits.controls(),
            record_reads: limits.record_reads(),
            upload_begins: limits.upload_begins(),
            artifact_reads: HeldReads::CONCURRENT_READS,
            change_reads: ChangesService::CONCURRENT_READS,
            deletions: limits.deletions(),
        }))
    }

    /// Admit `request` to its lane without waiting, or refuse it, naming the
    /// limit it found full.
    pub fn admit(&self, request: Request) -> Result<Admitted, LaneFull> {
        match self.0.take(request.lane()) {
            Ok(place) => Ok(Admitted { request, place }),
            Err(full) => Err(LaneFull {
                request_id: request.frame.id,
                limit_id: full.limit_id,
            }),
        }
    }

    /// Ordinary requests' pool: subscriptions and the browser session's HTTP
    /// routes take it themselves.
    pub fn requests(&self) -> &Arc<Semaphore> {
        self.0.requests()
    }

    pub fn record_reads(&self) -> &Arc<Semaphore> {
        self.0.record_reads()
    }

    #[cfg(test)]
    pub fn pool(&self, lane: ProductLane) -> Option<&Arc<Semaphore>> {
        self.0.pool(lane)
    }

    #[cfg(test)]
    pub fn controls(&self) -> &Arc<Semaphore> {
        self.pool(ProductLane::Controls).unwrap()
    }

    #[cfg(test)]
    pub fn deletions(&self) -> &Arc<Semaphore> {
        self.pool(ProductLane::Deletions).unwrap()
    }

    #[cfg(test)]
    pub fn upload_begins(&self) -> &Arc<Semaphore> {
        self.pool(ProductLane::UploadBegins).unwrap()
    }

    /// Put `pool` in `lane`'s place, for a test that closes one lane.
    #[cfg(test)]
    pub fn replace(&mut self, lane: ProductLane, pool: Arc<Semaphore>) {
        self.0.replace(lane, pool);
    }
}

/// A request refused because its lane's pool was full.
pub struct LaneFull {
    /// The refused frame's id, to answer it by.
    pub request_id: String,
    /// The limit the refusal is noted under.
    pub limit_id: &'static str,
}

/// A frame that was read, with the manifest method it names.
///
/// A frame naming no manifest method is still a request: it waits in the
/// `requests` lane, as any unknown method always has, and authorization
/// refuses it `unknown_method`.
pub struct Request {
    frame: RequestFrame,
    method: Option<ProductMethod>,
}

impl Request {
    pub fn decode(frame: RequestFrame) -> Self {
        let method = ProductMethod::parse(&frame.method);
        Self { frame, method }
    }

    pub fn lane(&self) -> ProductLane {
        self.method
            .map(ProductMethod::lane)
            .unwrap_or(ProductLane::Requests)
    }

    pub fn frame(&self) -> &RequestFrame {
        &self.frame
    }

    pub fn into_frame(self) -> RequestFrame {
        self.frame
    }
}

/// A request holding its lane's permit, which it keeps until it is answered.
/// Made only by [`Admission::admit`].
pub struct Admitted {
    request: Request,
    place: Place,
}

impl Admitted {
    /// A request with no permit to hold, for the tests' direct way in.
    #[cfg(test)]
    pub fn unmetered(request: Request) -> Self {
        Self {
            request,
            place: Place::unmetered(),
        }
    }

    pub fn request(&self) -> &Request {
        &self.request
    }

    pub fn into_parts(self) -> (Request, Place) {
        (self.request, self.place)
    }
}

/// A request whose method the session may call under current policy.
///
/// Made only by the socket's authorize step, once the method's grant (or a
/// paired session's own check) admitted it; a method the manifest does not
/// declare is never authorized.
pub struct Authorized {
    method: ProductMethod,
    frame: RequestFrame,
    initiation: Initiation,
}

impl Authorized {
    /// `request` authorized as `initiation`, or `None` when it names no
    /// manifest method.
    pub(super) fn new(request: Request, initiation: Initiation) -> Option<Self> {
        Some(Self {
            method: request.method?,
            frame: request.frame,
            initiation,
        })
    }

    pub fn method(&self) -> ProductMethod {
        self.method
    }

    pub fn into_parts(self) -> (RequestFrame, Initiation) {
        (self.frame, self.initiation)
    }
}

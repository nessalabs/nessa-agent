use std::sync::Arc;

use crate::product::method_list::ProductMethod;
use nessa_product_values::ProductLane;
use nessa_protocol::protocol::RequestFrame;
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

    pub fn lanes(&self) -> &Lanes {
        &self.0
    }

    pub fn admit(&self, request: Request) -> Result<Admitted, LaneFull> {
        match self.0.take(request.lane()) {
            Ok(place) => Ok(Admitted { request, place }),
            Err(full) => Err(LaneFull {
                frame: Box::new(request.frame),
                limit_id: full.limit_id,
            }),
        }
    }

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

    #[cfg(test)]
    pub fn replace(&mut self, lane: ProductLane, pool: Arc<Semaphore>) {
        self.0.replace(lane, pool);
    }
}

pub struct LaneFull {
    pub frame: Box<RequestFrame>,
    pub limit_id: &'static str,
}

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

pub struct Admitted {
    request: Request,
    place: Place,
}

impl Admitted {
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

pub struct Authorized {
    method: ProductMethod,
    frame: RequestFrame,
}

impl Authorized {
    pub(super) fn new(request: Request) -> Option<Self> {
        Some(Self {
            method: request.method?,
            frame: request.frame,
        })
    }

    pub fn method(&self) -> ProductMethod {
        self.method
    }

    pub fn into_frame(self) -> RequestFrame {
        self.frame
    }
}

use std::{
    future::Future,
    pin::pin,
    task::{Context, Poll, Waker},
};

use axum::{
    body::{to_bytes, Body},
    http::Request,
    Router,
};
use nessa_cloud_contract::DeviceKind;
use nessa_cloud_sealing::{signing_half, SigningSecret};
use sha2::{Digest, Sha256};
use tower::ServiceExt;
use zeroize::Zeroizing;

use super::{Asked, StandInCloud, StandInSignIn};
use crate::{
    application::{Arrival, Clock, CloudClient, SignedInClient},
    domain::{DeviceCard, ServiceAddress},
    infrastructure::{SeedKey, SystemClock},
};

pub const ACCOUNT_HEADER: &str = "nessa-stand-in-account";

impl StandInCloud {
    pub fn routed(address: ServiceAddress, router: Router) -> Self {
        let clock = SystemClock::default();
        Self::new(
            address,
            move || clock.wall_ms(),
            move |asked| at_once(answer(router.clone(), asked)),
        )
    }
}

impl StandInCloud {
    pub fn client_of(&self, account: &str, device: &str) -> SignedInClient {
        let seed = |of: &str| <[u8; 32]>::from(Sha256::digest(format!("{of} of {device}")));
        let signing = SigningSecret::from_bytes(Zeroizing::new(seed("signing")));
        let card = DeviceCard {
            device: device.to_owned(),
            kind: DeviceKind::Computer,
            name: "A computer".to_owned(),
            signing: signing_half(&signing),
            sealing: seed("sealing"),
        };
        CloudClient::builder(self.address().clone(), self.clone())
            .tries(1)
            .build()
            .expect("one try is allowed")
            .signed_in(StandInSignIn::new(
                self.sign_in(account, &card),
                SeedKey::new(signing),
            ))
    }
}

async fn answer(router: Router, asked: &Asked) -> Arrival {
    let request = Request::builder()
        .method(asked.method.as_str())
        .uri(&asked.target)
        .header("content-type", "application/json")
        .header(ACCOUNT_HEADER, &asked.account)
        .body(Body::from(asked.body.clone()))
        .expect("a checked request is a usable one");
    let answer = match router.oneshot(request).await {
        Ok(answer) => answer,
        Err(never) => match never {},
    };
    Arrival {
        status: answer.status().as_u16(),
        body: to_bytes(answer.into_body(), usize::MAX)
            .await
            .expect("a stand-in's answer is whole")
            .into(),
    }
}

fn at_once<Value>(work: impl Future<Output = Value>) -> Value {
    let mut context = Context::from_waker(Waker::noop());
    match pin!(tokio::task::unconstrained(work)).poll(&mut context) {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("a stand-in's router was waited for"),
    }
}

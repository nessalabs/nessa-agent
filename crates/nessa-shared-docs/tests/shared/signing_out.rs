use crate::served::{calls_to, served, sign_ins, signed_in};
use crate::world::{OWNER, PAGE};
use nessa_account_sign_in::application::SignedIn;
use nessa_cloud_contract::Mode;
use nessa_shared_docs::application::{LiveService, ServiceProblem};
use nessa_shared_docs::infrastructure::CloudLive;
use nessa_shared_docs::stand_ins::StandInLive;
use std::sync::Arc;
use std::time::Duration;

const SOON: Duration = Duration::from_secs(5);

#[tokio::test]
async fn spec_shareddoc_020_signing_out_closes_the_line_and_asks_nothing_more() {
    let live = StandInLive::new(OWNER);
    let room = live.publish(PAGE, Mode::Public);
    let vault = Arc::new(sign_ins(OWNER));
    let who = Arc::new(SignedIn::new(vault.clone()));
    let ours = CloudLive::new(calls_to(&served(&live).await), who.clone());
    let mut line = ours.connect(&room).await.unwrap();

    who.ends().await;
    let closes = async { while line.receive.recv().await.is_some() {} };
    tokio::time::timeout(SOON, closes).await.unwrap();
    let refused = Err(ServiceProblem::SignInRequired);
    assert_eq!(ours.page(PAGE).await, refused);
    assert_eq!(
        ours.connect(&room).await.map(|_| ()),
        Err(ServiceProblem::SignInRequired)
    );

    vault.now(Some(signed_in("zoe")));
    who.changes();
    assert!(who.pass().await.unwrap().is_some());
    assert_ne!(ours.page(PAGE).await, refused);
}

use std::sync::Arc;

use nessa_builders::infrastructure::PageSignIns;
use nessa_cloud_client::{CloudRequest, Target};
use nessa_cloud_contract::Account;

use crate::nessa_cloud::{
    builders::SignedInWire, publish::SignedInAccounts, seat::Seat,
    usage::infrastructure::CloudAccountRecord,
};

fn wire(seat: &Seat) -> SignedInWire {
    let records = Arc::new(CloudAccountRecord(seat.calls.clone()));
    SignedInWire::new(Arc::new(SignedInAccounts::new(
        seat.held(),
        seat.calls.clone(),
        records,
    )))
}

#[tokio::test]
async fn spec_pagebuild_024_one_request_never_works_for_two_sign_ins() {
    let seat = Seat::of("maya").await;
    let wire = wire(&seat);
    let me = CloudRequest::get(Target::of(&["accounts", "me"]).unwrap());
    let reads = |answer: Vec<u8>| serde_json::from_slice::<Account>(&answer).unwrap().account;
    let mayas = wire.current().await.unwrap();
    assert_eq!(mayas.account, "maya");
    assert_eq!(reads(mayas.calls.send(&me).await.unwrap()), "maya");

    seat.signed_in.ends().await;
    assert!(mayas.calls.send(&me).await.is_err(), "while signing out");
    seat.signs_in("ravi").await;
    let since = seat.service.sent().len();
    assert!(mayas.calls.send(&me).await.is_err(), "after ravi signed in");
    assert_eq!(seat.service.sent().len(), since);

    let next = wire.current().await.unwrap();
    assert_eq!(next.account, "ravi");
    assert_eq!(reads(next.calls.send(&me).await.unwrap()), "ravi");
}

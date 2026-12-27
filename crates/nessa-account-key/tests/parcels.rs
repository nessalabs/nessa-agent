mod support;

use nessa_account_key::{
    application::{OpenedParcel, ParcelOf},
    domain::AccountKeyProblem,
};
use nessa_cloud_contract::{NewParcel, ParcelWay};
use support::{order, Cloud, Device};

const INVITATION: &str = "invitation_11111111111111111111111111111111";

async fn packed(by: &Device, of: ParcelOf<'_>) -> NewParcel {
    let made = by.keys().parcel_key(of).await.unwrap();
    let parcel = NewParcel {
        key: made.key,
        locked_for: made.locked_for,
        locked: made.locked,
        label: nessa_cloud_sealing::to_text(&[1; 40]),
        signed_with: 0,
        signature: String::new(),
        parts: Vec::new(),
    };
    by.keys().sign_parcel(of, parcel).await.unwrap()
}

async fn opens(by: &Device, of: ParcelOf<'_>, parcel: &NewParcel) {
    let opened = by.keys().open_parcel(of, parcel).await;
    assert!(matches!(opened, Ok(OpenedParcel::With(_))));
}

#[tokio::test]
async fn spec_acctkey_033_a_parcel_opens_for_the_person_it_is_for_and_only_from_who_sent_it() {
    let cloud = Cloud::new();
    let giver = cloud.first_device(1, 1, 1).await;
    let receiver = cloud.first_device(2, 2, 2).await;
    let desktop = cloud.next_device(&receiver, 5).await;
    let stranger = cloud.first_device(3, 3, 3).await;
    let out = ParcelOf {
        invitation: INVITATION,
        way: ParcelWay::Out,
        giver: &giver.account,
        receiver: &receiver.account,
    };
    let back = ParcelOf {
        way: ParcelWay::Back,
        ..out
    };
    let not_allowed = Some(AccountKeyProblem::NotAllowed);
    for (of, from, to) in [(out, &giver, &receiver), (back, &receiver, &giver)] {
        let parcel = packed(from, of).await;
        opens(to, of, &parcel).await;
        for other in [from, &stranger] {
            let opened = other.keys().open_parcel(of, &parcel).await;
            assert_eq!(opened.err(), not_allowed);
            let made = to.keys().parcel_key(of).await;
            assert_eq!(made.err(), not_allowed);
            let signed = to.keys().sign_parcel(of, parcel.clone()).await;
            assert_eq!(signed.err(), not_allowed);
        }
        let mut relabeled = parcel.clone();
        relabeled.label = nessa_cloud_sealing::to_text(&[2; 40]);
        let opened = to.keys().open_parcel(of, &relabeled).await;
        assert_eq!(opened.err(), Some(AccountKeyProblem::NotTrusted));
    }

    let parcel = packed(&giver, out).await;
    opens(&desktop, out, &parcel).await;
    let forged = ParcelOf {
        giver: &stranger.account,
        ..out
    };
    let forged = packed(&stranger, forged).await;
    let opened = receiver.keys().open_parcel(out, &forged).await;
    assert_eq!(opened.err(), Some(AccountKeyProblem::NotTrusted));
    let to_oneself = ParcelOf {
        receiver: &giver.account,
        ..out
    };
    let made = giver.keys().parcel_key(to_oneself).await;
    assert_eq!(made.err(), not_allowed);
}

#[tokio::test]
async fn spec_acctkey_033_a_key_that_was_replaced_since_opens_what_was_locked_and_signs_nothing() {
    let cloud = Cloud::new();
    let giver = cloud.first_device(1, 1, 1).await;
    let receiver = cloud.first_device(2, 2, 2).await;
    let lost = cloud.next_device(&receiver, 5).await;
    let out = ParcelOf {
        invitation: INVITATION,
        way: ParcelWay::Out,
        giver: &giver.account,
        receiver: &receiver.account,
    };
    let back = ParcelOf {
        way: ParcelWay::Back,
        ..out
    };
    let sent = packed(&giver, out).await;
    let old = packed(&receiver, back).await;
    let keys = receiver.keys();
    keys.remove_device(order(keys), &lost.name, Some("code 2"))
        .await
        .unwrap();
    opens(&receiver, out, &sent).await;
    let opened = giver.keys().open_parcel(back, &old).await;
    assert!(matches!(opened, Ok(OpenedParcel::SignedWithAnOlderKey)));
    let again = packed(&receiver, back).await;
    opens(&giver, back, &again).await;
}

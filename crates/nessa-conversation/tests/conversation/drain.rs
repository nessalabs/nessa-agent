//! A cloud box's gateway drained before its stop (`gateway.drain`,
//! docs/state/services/gateway/cloud-box-sleep.md): admission closes only
//! when nothing runs, in the step that counts, and opens again on reopen or
//! when the gateway retires.
use super::*;
use crate::conversation_test_support::fixture;

const WAIT: Duration = Duration::from_millis(50);

#[tokio::test]
async fn an_idle_gateway_drains_holds_new_commands_and_admits_them_once_reopened() {
    let (service, _, _, _) = fixture(ConversationLimits::default());
    assert_eq!(service.drain(WAIT).await, Drain::Drained);
    assert!(service.drained());
    assert_eq!(service.drain(WAIT).await, Drain::Drained);
    let admitting = service.clone();
    let held = tokio::spawn(async move { admitting.admit().await.map(|_| ()).is_ok() });
    tokio::time::sleep(WAIT).await;
    assert!(!held.is_finished());
    service.reopen();
    assert!(!service.drained());
    assert!(held.await.unwrap());
    service.reopen();
}

#[tokio::test]
async fn an_admitted_command_still_running_keeps_the_gateway_open() {
    let (service, _, _, _) = fixture(ConversationLimits::default());
    let admitted = service.admit().await.unwrap();
    assert!(matches!(service.drain(WAIT).await, Drain::Busy(_)));
    assert!(!service.drained());
    drop(admitted);
    assert_eq!(service.drain(WAIT).await, Drain::Drained);
    service.reopen();
}

#[tokio::test]
async fn retiring_releases_a_drain_and_a_retired_gateway_does_not_drain() {
    let (service, _, _, _) = fixture(ConversationLimits::default());
    assert_eq!(service.drain(WAIT).await, Drain::Drained);
    service
        .retire("gateway_upgrade", "upgrade-one")
        .await
        .unwrap();
    service.reopen();
    assert_eq!(service.drain(WAIT).await, Drain::Retired);
}

use super::*;
use crate::application::AdmitOwnerPhoneReader;
use nessa_session_view::read_scope::ReadRefusal;
use std::{
    io::{self, Write},
    sync::Mutex,
};
use tracing::instrument::WithSubscriber;

#[derive(Clone, Default)]
struct Capture(Arc<Mutex<Vec<u8>>>);
struct Writer(Arc<Mutex<Vec<u8>>>);
impl Write for Writer {
    fn write(&mut self, value: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(value);
        Ok(value.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for Capture {
    type Writer = Writer;
    fn make_writer(&'a self) -> Writer {
        Writer(self.0.clone())
    }
}
fn subscriber(output: Capture) -> impl tracing::Subscriber + Send + Sync {
    tracing_subscriber::fmt()
        .with_ansi(false)
        .without_time()
        .with_max_level(tracing::Level::DEBUG)
        .with_writer(output)
        .finish()
}
fn text(output: &Capture) -> String {
    String::from_utf8(output.0.lock().unwrap().clone()).unwrap()
}
fn safe(text: &str, f: &Fixture, credential: &CredentialId) {
    assert!(text.contains("gateway=gateway"));
    assert!(text.contains("organization=org"));
    assert!(text.contains(&format!("credential={}", credential.as_str())));
    assert!(text.contains(&format!("receiver={}", f.receiver.receiver_id)));
    for forbidden in [
        "bearer",
        "signature",
        "private_key",
        "signer",
        "digest",
        "setup_code",
        "request_body",
        "prompt",
        "secret-sentinel",
    ] {
        assert!(!text.contains(forbidden), "unsafe trace field: {forbidden}");
    }
}
#[tokio::test]
async fn owner_phone_refusal_trace_retains_actual_cedar_linkage_forbid() {
    let f = fixture().await;
    let holding = ActualHolding(f.receivers.clone());
    let purposes = FixedPurpose {
        devices: f.devices.as_ref(),
        session: &f.session,
    };
    let output = Capture::default();
    let result = AdmitOwnerPhoneReader {
        purposes: &purposes,
        holding: Some(&holding),
        clock: &Time,
        gateway: &f.gateway,
        policy: Arc::new(CedarOwnerPhonePolicyEvaluator::new().unwrap()),
        access_policy: Some(crate::conversation_test_support::access_policy()),
    }
    .execute(&f.bootstrap)
    .with_subscriber(subscriber(output.clone()))
    .await;
    assert!(matches!(result, Err(ReadRefusal::WrongOwner)));
    let trace = text(&output);
    safe(&trace, &f, f.bootstrap.context().credential_id());
    assert!(trace.contains("rules=[\"owner-phone.invalid-linkage\"]"));
    assert!(trace.contains("outcome=\"policy_deny\""));
}
struct Fixed(fn() -> Result<OwnerPhoneDecision, AccessError>);
impl OwnerPhonePolicyEvaluator for Fixed {
    fn evaluate(&self, _: OwnerPhonePolicyFacts<'_>) -> Result<OwnerPhoneDecision, AccessError> {
        (self.0)()
    }
}
async fn refused(
    f: &Fixture,
    answer: fn() -> Result<OwnerPhoneDecision, AccessError>,
) -> (ReadRefusal, String) {
    let holding = ActualHolding(f.receivers.clone());
    let output = Capture::default();
    let result = AdmitOwnerPhoneReader {
        purposes: f.devices.as_ref(),
        holding: Some(&holding),
        clock: &Time,
        gateway: &f.gateway,
        policy: Arc::new(Fixed(answer)),
        access_policy: Some(crate::conversation_test_support::access_policy()),
    }
    .execute(&f.session)
    .with_subscriber(subscriber(output.clone()))
    .await;
    let trace = text(&output);
    safe(&trace, f, f.session.context().credential_id());
    match result {
        Err(refusal) => (refusal, trace),
        Ok(_) => panic!("the phone was let in"),
    }
}
#[tokio::test]
async fn owner_phone_refusal_trace_labels_an_empty_default_denial() {
    let f = fixture().await;
    let (refusal, trace) = refused(&f, || Ok(OwnerPhoneDecision::Deny { rules: vec![] })).await;
    assert_eq!(refusal, ReadRefusal::WrongOwner);
    assert!(trace.contains("rules=[]"));
    assert!(trace.contains("outcome=\"default_deny\""));
}
#[tokio::test]
async fn owner_phone_refusal_trace_tells_an_evaluator_failure_from_a_refusal() {
    let f = fixture().await;
    let (refusal, trace) = refused(&f, || Err(AccessError::Unavailable)).await;
    assert_eq!(refusal, ReadRefusal::Unverifiable);
    assert!(trace.contains("outcome=\"policy_error\""));
}

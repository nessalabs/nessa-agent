//! Product frames for one saved phone send.
use super::{command_failure, lookup_answer, receipt_params, send_answer, send_params};
use crate::outbox::{
    Delivery, LookupAnswer, PhoneCommandId, PhoneFailure, PhoneImage, PhoneIntent, ReceiptEffect,
    ReceiptStage, SendAnswer,
};
use nessa_agent_domain::agent_execution::executions::ExecutionId;
use nessa_agent_domain::common::value_objects::{ImageMediaType, Sha256Digest};
use nessa_contract_sessions::shapes::{
    SessionCommandOperation, SessionCommandOutcome, SessionCommandStage, SessionDisposition,
    SessionReceipt, SessionsGetReceiptResult,
};
use nessa_product_values::shapes::SessionErrorCode;

fn intent() -> PhoneIntent {
    let image = PhoneImage::new(
        Sha256Digest::parse(
            "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        )
        .unwrap(),
        ImageMediaType::parse("image/png").unwrap(),
        8,
    )
    .unwrap();
    PhoneIntent::new(
        "01234567-89ab-4cde-8f01-23456789abcd",
        PhoneCommandId::new("command-1").unwrap(),
        ExecutionId::new("turn-1").unwrap(),
        "hello",
        vec![image],
    )
    .unwrap()
}

#[test]
fn send_params_repeat_the_saved_fields_and_carry_no_files() {
    let params = send_params(&intent());
    assert_eq!(params.request_id, "command-1");
    assert_eq!(params.turn_id, "turn-1");
    assert_eq!(params.text, "hello");
    assert!(params.files.is_empty());
    assert_eq!(params.attachments.len(), 1);
    assert_eq!(params.attachments[0].media_type, "image/png");
    assert_eq!(params.attachments[0].size, 8);
}

#[test]
fn receipt_params_are_a_submit_lookup_of_the_same_bytes() {
    let params = receipt_params(&intent());
    assert_eq!(params.operation, SessionCommandOperation::Submit);
    assert_eq!(params.of_request_id, "command-1");
    assert_eq!(params.turn_id.as_deref(), Some("turn-1"));
    assert_eq!(params.text.as_deref(), Some("hello"));
    assert_eq!(params.files.as_ref().map(Vec::len), Some(0));
    assert_eq!(params.attachments.as_ref().map(Vec::len), Some(1));
    assert!(params.agent.is_none());
}

#[test]
fn a_disposition_is_the_contract_delivery_and_a_blank_execution_is_not() {
    let receipt = SessionReceipt {
        turn_id: "turn-1".to_owned(),
        disposition: SessionDisposition::Injected,
    };
    assert_eq!(
        send_answer(&intent(), receipt).unwrap(),
        SendAnswer::Receipt(Delivery::Injected)
    );
    let blank = SessionReceipt {
        turn_id: String::new(),
        disposition: SessionDisposition::Settled,
    };
    assert!(send_answer(&intent(), blank).is_err());
    let other_turn = SessionReceipt {
        turn_id: "turn-other".to_owned(),
        disposition: SessionDisposition::Injected,
    };
    assert!(send_answer(&intent(), other_turn).is_err());
}

#[test]
fn a_receipt_result_keeps_found_stage_and_effect_together() {
    let missing = SessionsGetReceiptResult {
        found: false,
        of_request_id: "command-1".to_owned(),
        stage: None,
        outcome: None,
    };
    assert_eq!(
        lookup_answer(&intent(), missing).unwrap(),
        LookupAnswer::NotFound
    );
    let settled = SessionsGetReceiptResult {
        found: true,
        of_request_id: "command-1".to_owned(),
        stage: Some(SessionCommandStage::Settled),
        outcome: Some(SessionCommandOutcome::UnavailableAfterSave),
    };
    assert_eq!(
        lookup_answer(&intent(), settled).unwrap(),
        LookupAnswer::Found {
            stage: ReceiptStage::Settled,
            effect: Some(ReceiptEffect::UnavailableAfterSave),
        }
    );
    let staged = SessionsGetReceiptResult {
        found: false,
        of_request_id: "command-1".to_owned(),
        stage: Some(SessionCommandStage::Accepted),
        outcome: None,
    };
    assert!(lookup_answer(&intent(), staged).is_err());
    let early_effect = SessionsGetReceiptResult {
        found: true,
        of_request_id: "command-1".to_owned(),
        stage: Some(SessionCommandStage::Accepted),
        outcome: Some(SessionCommandOutcome::Dispatched),
    };
    assert!(lookup_answer(&intent(), early_effect).is_err());
    let other_command = SessionsGetReceiptResult {
        found: false,
        of_request_id: "command-other".to_owned(),
        stage: None,
        outcome: None,
    };
    assert!(lookup_answer(&intent(), other_command).is_err());
    let ready = SessionsGetReceiptResult {
        found: true,
        of_request_id: "command-1".to_owned(),
        stage: Some(SessionCommandStage::Ready),
        outcome: None,
    };
    assert!(lookup_answer(&intent(), ready).is_err());
    for outcome in [
        None,
        Some(SessionCommandOutcome::Withdrawn),
        Some(SessionCommandOutcome::Cancelled),
        Some(SessionCommandOutcome::AlreadyFinal),
    ] {
        let impossible = SessionsGetReceiptResult {
            found: true,
            of_request_id: "command-1".to_owned(),
            stage: Some(SessionCommandStage::Settled),
            outcome,
        };
        assert!(lookup_answer(&intent(), impossible).is_err());
    }
}

#[test]
fn an_unknown_refusal_code_is_not_guessed() {
    assert_eq!(
        command_failure("not_allowed").unwrap(),
        PhoneFailure::Forbidden
    );
    assert_eq!(
        command_failure("turn_running").unwrap(),
        PhoneFailure::Conversation(SessionErrorCode::TurnRunning)
    );
    assert!(command_failure("not_a_real_code").is_err());
}

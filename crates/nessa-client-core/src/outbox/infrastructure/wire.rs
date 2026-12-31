//! Product frames for one saved phone send. The outbox owns when they are asked.

use crate::outbox::domain::{
    submit_outcome, Delivery, LookupAnswer, PhoneFailure, PhoneIntent, ReceiptEffect, ReceiptStage,
    SendAnswer,
};
use nessa_contract_sessions::shapes::{
    ImageAttachment, SessionCommandOperation, SessionCommandOutcome, SessionCommandStage,
    SessionDisposition, SessionReceipt, SessionSendParams, SessionsGetReceiptParams,
    SessionsGetReceiptResult,
};
/// `sessions.send` params from the saved intent. `files` is empty.
pub fn send_params(intent: &PhoneIntent) -> SessionSendParams {
    SessionSendParams {
        uploads: None,
        session_id: intent.conversation().to_string(),
        request_id: intent.command().as_str().to_owned(),
        turn_id: intent.turn().as_str().to_owned(),
        text: intent.text().to_owned(),
        attachments: attachments(intent),
        files: Vec::new(),
        spoken: None,
        artifact: None,
        press: None,
        screen: None,
        if_ask_id: None,
        returns_ask: None,
        follow_up_of: None,
        voice_grant_id: None,
        if_selection: None,
    }
}

/// `sessions.getReceipt` params. `operation` is `submit`. The bytes match the send.
pub fn receipt_params(intent: &PhoneIntent) -> SessionsGetReceiptParams {
    SessionsGetReceiptParams {
        if_ask_id: None,
        returns_ask: None,
        follow_up_of: None,
        uploads: None,
        session_id: intent.conversation().to_string(),
        of_request_id: intent.command().as_str().to_owned(),
        operation: SessionCommandOperation::Submit,
        turn_id: Some(intent.turn().as_str().to_owned()),
        text: Some(intent.text().to_owned()),
        attachments: Some(attachments(intent)),
        files: Some(Vec::new()),
        agent: None,
        model: None,
        approval_mode: None,
        environment: None,
        base: None,
        project_id: None,
        starts_with: None,
        artifact: None,
        press: None,
    }
}

/// A `sessions.send` payload, or a broken answer.
///
/// The receipt's execution must be this intent's turn. Another turn's
/// disposition is not applied.
pub fn send_answer(intent: &PhoneIntent, receipt: SessionReceipt) -> Result<SendAnswer, ()> {
    if receipt.turn_id != intent.turn().as_str() {
        return Err(());
    }
    let delivery = match receipt.disposition {
        SessionDisposition::Queued => Delivery::Queued,
        SessionDisposition::Injected => Delivery::Injected,
        SessionDisposition::Settled => Delivery::Settled,
    };
    Ok(SendAnswer::Receipt(delivery))
}

/// A `sessions.getReceipt` payload for a submit lookup.
///
/// `ready` is creation's terminal stage. A settled submit receipt with no
/// effect, or with a stop effect (`withdrawn`, `cancelled`, `already_final`),
/// is a protocol failure. The request id must be this intent's command.
pub fn lookup_answer(
    intent: &PhoneIntent,
    result: SessionsGetReceiptResult,
) -> Result<LookupAnswer, ()> {
    if result.of_request_id != intent.command().as_str() {
        return Err(());
    }
    if !result.found {
        if result.stage.is_some() || result.outcome.is_some() {
            return Err(());
        }
        return Ok(LookupAnswer::NotFound);
    }
    let stage = match result.stage {
        Some(SessionCommandStage::Accepted) => ReceiptStage::Accepted,
        Some(SessionCommandStage::Attempted) => ReceiptStage::Attempted,
        Some(SessionCommandStage::Ready) => ReceiptStage::Ready,
        Some(SessionCommandStage::Settled) => ReceiptStage::Settled,
        None => return Err(()),
    };
    let effect = match result.outcome {
        None => None,
        Some(SessionCommandOutcome::Dispatched) => Some(ReceiptEffect::Dispatched),
        Some(SessionCommandOutcome::Withdrawn) => Some(ReceiptEffect::Withdrawn),
        Some(SessionCommandOutcome::Cancelled) => Some(ReceiptEffect::Cancelled),
        Some(SessionCommandOutcome::AlreadyFinal) => Some(ReceiptEffect::AlreadyFinal),
        Some(SessionCommandOutcome::NoEffect) => Some(ReceiptEffect::NoEffect),
        Some(SessionCommandOutcome::RefusedAfterSave) => Some(ReceiptEffect::RefusedAfterSave),
        Some(SessionCommandOutcome::UnavailableAfterSave) => {
            Some(ReceiptEffect::UnavailableAfterSave)
        }
    };
    if submit_outcome(stage, effect).is_none() {
        return Err(());
    }
    Ok(LookupAnswer::Found { stage, effect })
}

/// A refusal code this client was taught. Anything else is not guessed.
pub fn command_failure(code: &str) -> Result<PhoneFailure, ()> {
    match code {
        "not_allowed" => Ok(PhoneFailure::Forbidden),
        "not_signed_in" => Ok(PhoneFailure::Unauthorized),
        _ => serde_json::from_value(serde_json::Value::String(code.to_owned()))
            .map(PhoneFailure::Conversation)
            .map_err(|_| ()),
    }
}

#[cfg(test)]
#[path = "../../../tests/outbox/wire.rs"]
mod tests;

fn attachments(intent: &PhoneIntent) -> Vec<ImageAttachment> {
    intent
        .images()
        .iter()
        .map(|image| ImageAttachment {
            digest: image.digest(),
            media_type: image.media_type().to_owned(),
            size: image.size(),
        })
        .collect()
}

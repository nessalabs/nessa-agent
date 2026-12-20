//! One transaction advances the contiguous source cursor with its delivery.
use super::journal::{commit, delivery_audit};
use super::publication::publish;
use super::stored::{self, StoredDelivery};
use super::{codec, cursor, integer, unavailable};
use crate::application::{DeliveryCause, OutboxError, QueuedRecord, MAX_BODY_BYTES};
use crate::domain::Delivery;
use nessa_local_database::rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;
use uuid::Uuid;

pub(super) fn queue(
    connection: &mut Connection,
    audit: &Path,
    record: QueuedRecord,
) -> Result<Uuid, OutboxError> {
    if record.body.len() > MAX_BODY_BYTES
        || nessa_routing_core::webhooks::check_queue_position(
            record.expected_after,
            record.position,
        )
        .is_err()
        || record.scope.access_epoch().as_str() != format!("epoch-{}", record.epoch)
    {
        return Err(OutboxError::Invalid);
    }
    let registration = record.registration.to_string();
    let conversation = record.conversation.to_string();
    cursor::check_identity(&registration, &conversation, &record.scope)?;
    let scope = codec::scope_text(&record.scope)?;
    let position = integer(record.position)?;
    let transaction = connection.transaction().map_err(unavailable)?;
    let current_registration = transaction
        .query_row(
            &format!("{} FROM registrations WHERE id=?1", super::registry::SELECT),
            [&registration],
            |row| super::registry::StoredRegistration::row(row, 0),
        )
        .optional()
        .map_err(super::cursor::row_error)?
        .map(super::registry::StoredRegistration::checked)
        .transpose()?;
    if !current_registration.is_some_and(|saved| saved.lifecycle.retains_queued()) {
        return Err(OutboxError::Conflict);
    }
    let current = cursor::read(&transaction, record.registration, &record.conversation)?;
    if let Some(expected) = &record.expected_source {
        cursor::check_identity(&registration, &conversation, expected)?;
    }
    let current_state = current
        .as_ref()
        .map(|prior| nessa_routing_core::webhooks::CursorState {
            position: prior.position,
            reset_required: prior.reset_required,
        });
    let same_source = current
        .as_ref()
        .is_some_and(|prior| codec::same_source(&prior.scope, &record.scope));
    let expected_matches_current_source = current.as_ref().is_some_and(|prior| {
        record
            .expected_source
            .as_ref()
            .is_some_and(|expected| codec::same_source(&prior.scope, expected))
    });
    let capture_matches_reset = current
        .as_ref()
        .is_some_and(|prior| prior.reset == record.capture);
    match nessa_routing_core::webhooks::evaluate_cursor_source_for_queue(
        current_state,
        same_source,
        expected_matches_current_source,
        capture_matches_reset,
        record.capture.is_some(),
    )
    .map_err(cursor_error)?
    {
        nessa_routing_core::webhooks::CursorSourceDecision::Continue => {}
        nessa_routing_core::webhooks::CursorSourceDecision::ObserveSourceReset => {
            let prior = current
                .as_ref()
                .expect("ObserveSourceReset requires a prior cursor");
            super::source_reset::observe(
                &transaction,
                record.registration,
                &record.conversation,
                prior,
                &record.scope,
                record.initiator,
                record.observed_at_ms,
            )?;
            commit(
                transaction,
                Some(record.registration),
                record.observed_at_ms,
            )?;
            publish(connection, audit)?;
            return Err(OutboxError::ResetRequired);
        }
    }
    let existing:Option<(StoredDelivery,Vec<u8>)>=transaction.query_row(
        &format!("{},body FROM deliveries WHERE registration=?1 AND conversation=?2 AND incarnation=?3 AND position=?4",stored::SELECT),
        params![registration,conversation,record.scope.incarnation().as_str(),position],
        |r|Ok((StoredDelivery::row(r)?,r.get(10)?)),
    ).optional().map_err(unavailable)?;
    if let Some((saved, body)) = existing {
        let existing = saved.checked(&transaction)?;
        if codec::scope_text(&existing.scope)? != scope
            || body != record.body
            || existing.delivery.epoch() != record.epoch
        {
            return Err(OutboxError::Conflict);
        }
        return Ok(existing.delivery.id());
    }
    let current_cursor_count = if current.is_none() {
        super::capacity::cursor_count(&transaction, record.registration)?
    } else {
        0
    };
    nessa_routing_core::webhooks::evaluate_cursor_advance_for_queue(
        current_state,
        record.expected_after,
        record.position,
        current_cursor_count,
        crate::application::MAX_CURSORS,
    )
    .map_err(cursor_error)?;
    let delivery = Delivery::queued(record.id, record.epoch);
    transaction.execute(
        "INSERT INTO deliveries(id,registration,conversation,incarnation,position,scope,body,state) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
        params![record.id.to_string(),registration,conversation,record.scope.incarnation().as_str(),position,scope,record.body,codec::encode(&delivery)?],
    ).map_err(unavailable)?;
    transaction.execute(
        "INSERT INTO cursors(registration,conversation,scope,position) VALUES(?1,?2,?3,?4) ON CONFLICT(registration,conversation) DO UPDATE SET scope=excluded.scope,position=excluded.position",
        params![registration,conversation,scope,position],
    ).map_err(unavailable)?;
    delivery_audit(
        &transaction,
        &delivery,
        None,
        DeliveryCause::SourceQueued {
            initiator: record.initiator,
        },
        record.observed_at_ms,
    )?;
    commit(
        transaction,
        Some(record.registration),
        record.observed_at_ms,
    )?;
    publish(connection, audit)?;
    Ok(record.id)
}

fn cursor_error(error: nessa_routing_core::webhooks::CursorError) -> OutboxError {
    match error {
        nessa_routing_core::webhooks::CursorError::Invalid => OutboxError::Invalid,
        nessa_routing_core::webhooks::CursorError::Conflict => OutboxError::Conflict,
        nessa_routing_core::webhooks::CursorError::ResetRequired => OutboxError::ResetRequired,
        nessa_routing_core::webhooks::CursorError::Capacity => OutboxError::Capacity,
    }
}

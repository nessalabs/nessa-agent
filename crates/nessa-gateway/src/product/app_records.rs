use super::installed_apps::code;
use super::socket::{bounded_success, failure, failure_with_details};
use super::state::ProductRouteState;
use nessa_app_package::{
    read_record_value, AppRecord as HeldRecord, RecordKey, RecordPrefix, RecordWriter,
};
use nessa_auth::application::session::ScopedAppSession;
use nessa_installed_apps::application::{caller_of, AppsCaller, InstalledApps};
use nessa_installed_apps::record::{Cursor, Expected};
use nessa_installed_apps::records::RecordsError;
use nessa_protocol::product::generated::{
    AppRecord, AppRecordConflict, AppRecordCursor, AppRecordDeleteParams, AppRecordDeleteResult,
    AppRecordErrorCode, AppRecordListParams, AppRecordListResult, AppRecordReadParams,
    AppRecordReadResult, AppRecordWriteParams, AppRecordWriteResult,
};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use nessa_types::app_identity::ExtensionAppId;
use serde::de::DeserializeOwned;

enum Refused {
    Invalid,
    Records(RecordsError),
}

impl From<RecordsError> for Refused {
    fn from(error: RecordsError) -> Self {
        Self::Records(error)
    }
}

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &ScopedAppSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Some(apps) = state.accounts.apps.as_deref() else {
        return failure(&frame.id, "unavailable");
    };
    let caller = caller_of(session.app_identity());
    answer(apps, session.binding().app(), caller, frame).await
}

async fn answer(
    apps: &InstalledApps,
    app: &ExtensionAppId,
    caller: AppsCaller,
    frame: RequestFrame,
) -> OutgoingMessage {
    let id = frame.id.clone();
    let answered = match frame.method.as_str() {
        "record.list" => list(apps, app, frame).await,
        "record.read" => read(apps, app, frame).await,
        "record.write" => write(apps, app, frame).await,
        "record.delete" => delete(apps, app, caller, frame).await,
        _ => return failure(&id, "forbidden"),
    };
    answered.unwrap_or_else(|refused| refusal(&id, refused))
}

fn params<T: DeserializeOwned>(frame: &RequestFrame) -> Result<T, Refused> {
    serde_json::from_value(frame.params.clone()).map_err(|_| Refused::Invalid)
}

async fn list(
    apps: &InstalledApps,
    app: &ExtensionAppId,
    frame: RequestFrame,
) -> Result<OutgoingMessage, Refused> {
    let asked: AppRecordListParams = params(&frame)?;
    let prefix =
        RecordPrefix::new(asked.prefix.unwrap_or_default()).map_err(|_| Refused::Invalid)?;
    let after = asked.after.map(|cursor| Cursor {
        revision: cursor.revision,
        deletions: cursor.deletions,
    });
    let page = apps.records(app.clone(), prefix, after).await?;
    Ok(bounded_success(
        &frame.id,
        &AppRecordListResult {
            records: page.records.into_iter().map(shown).collect(),
            cursor: AppRecordCursor {
                revision: page.cursor.revision,
                deletions: page.cursor.deletions,
            },
            more: page.more,
            restarted: page.restarted,
        },
    ))
}

async fn read(
    apps: &InstalledApps,
    app: &ExtensionAppId,
    frame: RequestFrame,
) -> Result<OutgoingMessage, Refused> {
    let asked: AppRecordReadParams = params(&frame)?;
    let key = RecordKey::new(asked.key).map_err(|_| Refused::Invalid)?;
    let record = apps.record_at(app.clone(), key).await?.map(shown);
    Ok(bounded_success(&frame.id, &AppRecordReadResult { record }))
}

async fn write(
    apps: &InstalledApps,
    app: &ExtensionAppId,
    frame: RequestFrame,
) -> Result<OutgoingMessage, Refused> {
    let asked: AppRecordWriteParams = params(&frame)?;
    let key = RecordKey::new(asked.key).map_err(|_| Refused::Invalid)?;
    let value = read_record_value(asked.json).map_err(|_| Refused::Invalid)?;
    let revision = apps
        .write_record(
            app.clone(),
            key,
            value,
            Expected::if_revision(asked.if_revision),
            RecordWriter::App,
        )
        .await?;
    Ok(bounded_success(
        &frame.id,
        &AppRecordWriteResult { revision },
    ))
}

async fn delete(
    apps: &InstalledApps,
    app: &ExtensionAppId,
    caller: AppsCaller,
    frame: RequestFrame,
) -> Result<OutgoingMessage, Refused> {
    let asked: AppRecordDeleteParams = params(&frame)?;
    let key = RecordKey::new(asked.key).map_err(|_| Refused::Invalid)?;
    let deleted = apps
        .delete_record(
            caller,
            frame.id.clone(),
            app.clone(),
            key,
            Expected::if_revision(asked.if_revision),
        )
        .await?;
    Ok(bounded_success(
        &frame.id,
        &AppRecordDeleteResult { deleted },
    ))
}

fn shown(record: HeldRecord) -> AppRecord {
    AppRecord {
        key: record.key,
        json: record.json,
        revision: record.revision,
        conversation_id: match record.writer {
            RecordWriter::App => None,
            RecordWriter::Agent { chat } => Some(chat),
        },
    }
}

fn refusal(id: &str, refused: Refused) -> OutgoingMessage {
    match refused {
        Refused::Invalid | Refused::Records(RecordsError::TooLarge) => {
            failure(id, "invalid_request")
        }
        Refused::Records(RecordsError::Full) => {
            failure(id, AppRecordErrorCode::AppRecordsFull.as_str())
        }
        Refused::Records(RecordsError::Apps(error)) => failure(id, code(error).as_str()),
        Refused::Records(RecordsError::Conflict { held }) => {
            let code = AppRecordErrorCode::AppRecordConflict.as_str();
            let conflict = AppRecordConflict {
                revision: held.unwrap_or(0),
            };
            match serde_json::to_value(&conflict) {
                Ok(details) => failure_with_details(id, code, details),
                Err(_) => failure(id, code),
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tests/product/app_records.rs"]
mod tests;

use super::mirrors::{current, key, link};
use super::store::{failed, LocalIssueStore};
use crate::application::StoreError;
use crate::application::{
    IssueFuture, Journaled, MirrorBinding, MirrorLinkRow, ProviderWriteJournal, WriteAct, WriteKey,
    WriteReceipt, WriteRow, WriteSettled,
};
use crate::domain::IssueId;
use nessa_local_database::rusqlite::{params, Connection, ErrorCode, OptionalExtension};

fn lost_to_restart(
    connection: &Connection,
    binding: &MirrorBinding,
    run: &str,
    at: i64,
) -> Result<(), crate::application::StoreError> {
    let [org, kind, id, project, registration] = key(binding);
    connection
        .execute(
            "UPDATE provider_writes SET state = 'unknown', settled_at = ?7 \
             WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3 AND project = ?4 \
             AND registration = ?5 AND state = 'sent' AND run <> ?6",
            params![org, kind, id, project, registration, run, at],
        )
        .map_err(failed)?;
    Ok(())
}

fn journal(
    connection: &mut Connection,
    binding: &MirrorBinding,
    receipt: &WriteReceipt,
) -> Result<Journaled, crate::application::StoreError> {
    if !current(connection, binding)? {
        return Ok(Journaled::Denied);
    }
    lost_to_restart(connection, binding, &receipt.run, receipt.at)?;
    let [org, kind, id, project, registration] = key(binding);
    let (act, target, reaction, wanted) = match &receipt.act {
        WriteAct::Comment { .. } => ("comment", None, None, None),
        WriteAct::React {
            target,
            reaction,
            on,
        } => (
            "react",
            Some(target.clone().unwrap_or_default()),
            Some(reaction.as_str()),
            Some(i64::from(*on)),
        ),
    };
    let (state, settled) = if receipt.permitted {
        ("sent", None)
    } else {
        ("denied", Some(receipt.at))
    };
    let inserted = connection.execute(
        "INSERT INTO provider_writes (organization_id, owner_kind, owner_id, project, \
         registration, intent, run, handle, scope, version, writer, kind, target, reaction, \
         wanted, state, at, settled_at, decided_by) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19)",
        params![
            org,
            kind,
            id,
            project,
            registration,
            receipt.intent,
            receipt.run,
            receipt.handle,
            receipt.scope,
            receipt.version,
            receipt.writer,
            act,
            target,
            reaction,
            wanted,
            state,
            receipt.at,
            settled,
            serde_json::to_string(&receipt.decided_by).map_err(|_| StoreError::Unavailable)?
        ],
    );
    match inserted {
        Ok(_) if receipt.permitted => Ok(Journaled::Send),
        Ok(_) => Ok(Journaled::Denied),
        Err(error) if error.sqlite_error_code() == Some(ErrorCode::ConstraintViolation) => {
            let known: bool = connection
                .query_row(
                    "SELECT EXISTS (SELECT 1 FROM provider_writes WHERE organization_id = ?1 \
                     AND owner_kind = ?2 AND owner_id = ?3 AND project = ?4 \
                     AND registration = ?5 AND intent = ?6)",
                    params![org, kind, id, project, registration, receipt.intent],
                    |row| row.get(0),
                )
                .map_err(failed)?;
            Ok(if known {
                Journaled::Replayed
            } else {
                Journaled::Busy
            })
        }
        Err(error) => Err(failed(error)),
    }
}

fn settle(
    connection: &Connection,
    binding: &MirrorBinding,
    write: &WriteKey,
    settled: &WriteSettled,
    at: i64,
) -> Result<bool, crate::application::StoreError> {
    let [org, kind, id, project, registration] = key(binding);
    let (state, outcome) = match settled {
        WriteSettled::Applied { comment } => ("applied", comment.clone()),
        WriteSettled::Failed { code } => ("failed", Some(code.clone())),
        WriteSettled::Unknown => ("unknown", None),
    };
    let changed = connection
        .execute(
            "UPDATE provider_writes SET state = ?7, outcome = ?8, settled_at = ?9 \
             WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3 AND project = ?4 \
             AND registration = ?5 AND intent = ?6 AND state = 'sent' AND run = ?10 AND at = ?11",
            params![
                org,
                kind,
                id,
                project,
                registration,
                write.intent,
                state,
                outcome,
                at,
                write.run,
                write.sent_at
            ],
        )
        .map_err(failed)?;
    Ok(changed == 1)
}

fn read(
    connection: &Connection,
    binding: &MirrorBinding,
    intent: &str,
    run: &str,
) -> Result<Option<WriteRow>, crate::application::StoreError> {
    let [org, kind, id, project, registration] = key(binding);
    connection
        .query_row(
            "SELECT intent, CASE WHEN state = 'sent' AND run <> ?7 THEN 'unknown' ELSE state END, \
             outcome FROM provider_writes WHERE organization_id = ?1 AND owner_kind = ?2 \
             AND owner_id = ?3 AND project = ?4 AND registration = ?5 AND intent = ?6",
            params![org, kind, id, project, registration, intent, run],
            |row| {
                Ok(WriteRow {
                    intent: row.get(0)?,
                    state: row.get(1)?,
                    outcome: row.get(2)?,
                })
            },
        )
        .optional()
        .map_err(failed)
}

impl ProviderWriteJournal for LocalIssueStore {
    fn mirror_link(
        &self,
        binding: MirrorBinding,
        issue: IssueId,
    ) -> IssueFuture<'_, Option<MirrorLinkRow>> {
        self.run(move |connection| {
            if !current(connection, &binding)? {
                return Ok(None);
            }
            let [org, kind, id, project, registration] = key(&binding);
            let handle: Option<String> = connection
                .query_row(
                    "SELECT handle FROM provider_links WHERE organization_id = ?1 \
                     AND owner_kind = ?2 AND owner_id = ?3 AND project = ?4 \
                     AND registration = ?5 AND issue = ?6",
                    params![org, kind, id, project, registration, issue.as_str()],
                    |row| row.get(0),
                )
                .optional()
                .map_err(failed)?;
            match handle {
                Some(handle) => link(connection, &binding, &handle),
                None => Ok(None),
            }
        })
    }

    fn journal_write(
        &self,
        binding: MirrorBinding,
        receipt: WriteReceipt,
    ) -> IssueFuture<'_, Journaled> {
        self.run(move |connection| journal(connection, &binding, &receipt))
    }

    fn settle_write(
        &self,
        binding: MirrorBinding,
        write: WriteKey,
        settled: WriteSettled,
        at: i64,
    ) -> IssueFuture<'_, bool> {
        self.run(move |connection| settle(connection, &binding, &write, &settled, at))
    }

    fn read_write(
        &self,
        binding: MirrorBinding,
        intent: String,
        run: String,
    ) -> IssueFuture<'_, Option<WriteRow>> {
        self.run(move |connection| read(connection, &binding, &intent, &run))
    }
}

#[cfg(test)]
#[path = "../../tests/infrastructure/provider_writes.rs"]
mod tests;

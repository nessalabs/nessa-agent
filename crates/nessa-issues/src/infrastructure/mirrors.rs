use super::store::{begin, commit_in, failed, insert_issue, read_id, unreadable, LocalIssueStore};
use crate::application::{
    github_number, github_reference, IssueFuture, MirrorBinding, MirrorCard, MirrorLinkRow,
    MirrorPage, MirrorRefusal, MirrorStore, MirrorWrite, PageEffect, ScopeRow, ScopeSet, Shared,
    StoreError, SyncOutcome, GITHUB_REGISTRATION,
};
use crate::domain::{
    Actor, Entry, EntryId, EntryKind, ExternalSource, IssueId, IssueRefusal, ProviderFields,
};
use nessa_local_database::rusqlite::{params, Connection, OptionalExtension, Transaction};

pub const NATIVE_MAX_BYTES: usize = 64 * 1024;

fn int(value: u64) -> Result<i64, StoreError> {
    i64::try_from(value).map_err(|_| StoreError::Unavailable)
}

fn count(value: i64) -> Result<u64, StoreError> {
    u64::try_from(value).map_err(|_| unreadable("count"))
}

pub(super) fn key(binding: &MirrorBinding) -> [String; 5] {
    [
        binding.owner.organization().as_str().to_owned(),
        binding.owner.subject().kind().to_owned(),
        binding.owner.subject().id().to_owned(),
        binding.project.as_str().to_owned(),
        binding.registration.clone(),
    ]
}

pub(super) fn current(
    connection: &Connection,
    binding: &MirrorBinding,
) -> Result<bool, StoreError> {
    let [org, kind, id, project, registration] = key(binding);
    connection
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM project_sources \
             WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3 AND project = ?4 \
             AND state = 'armed' AND source_version = ?6 \
             AND ((kind = 'nessa' AND provider_registration = ?5) \
               OR (kind = 'github' AND ?5 = ?7)))",
            params![
                org,
                kind,
                id,
                project,
                registration,
                int(binding.version)?,
                GITHUB_REGISTRATION
            ],
            |row| row.get(0),
        )
        .map_err(failed)
}

fn scope_rows(
    connection: &Connection,
    binding: &MirrorBinding,
) -> Result<Vec<ScopeRow>, StoreError> {
    let [org, kind, id, project, registration] = key(binding);
    let mut statement = connection
        .prepare(
            "SELECT scope, epoch, cursor, scanning, scan_cursor FROM provider_scopes \
             WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3 AND project = ?4 \
             AND registration = ?5 AND source_version = ?6 ORDER BY scope",
        )
        .map_err(failed)?;
    let rows = statement
        .query_map(
            params![org, kind, id, project, registration, int(binding.version)?],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, bool>(3)?,
                    row.get::<_, Option<String>>(4)?,
                ))
            },
        )
        .map_err(failed)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(failed)?;
    rows.into_iter()
        .map(|(scope, epoch, cursor, scanning, scan_cursor)| {
            Ok(ScopeRow {
                scope,
                epoch: count(epoch)?,
                cursor,
                scanning,
                scan_cursor,
            })
        })
        .collect()
}

fn scope_row(
    connection: &Connection,
    binding: &MirrorBinding,
    scope: &str,
) -> Result<Option<ScopeRow>, StoreError> {
    Ok(scope_rows(connection, binding)?
        .into_iter()
        .find(|row| row.scope == scope))
}

pub(super) fn link(
    connection: &Connection,
    binding: &MirrorBinding,
    handle: &str,
) -> Result<Option<MirrorLinkRow>, StoreError> {
    let [org, kind, id, project, registration] = key(binding);
    let row: Option<(String, Option<String>, String, String, String, bool)> = connection
        .query_row(
            "SELECT handle, issue, scope, item, version, shared FROM provider_links \
             WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3 AND project = ?4 \
             AND registration = ?5 AND handle = ?6",
            params![org, kind, id, project, registration, handle],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                ))
            },
        )
        .optional()
        .map_err(failed)?;
    row.map(|(handle, issue, scope, item, version, shared)| {
        Ok(MirrorLinkRow {
            handle,
            issue: issue
                .map(|issue| IssueId::new(&issue).map_err(|_| unreadable("link issue")))
                .transpose()?,
            scope,
            item,
            version,
            shared,
        })
    })
    .transpose()
}

fn seen_status(
    transaction: &Transaction<'_>,
    binding: &MirrorBinding,
    handle: &str,
) -> Result<Option<crate::domain::Status>, StoreError> {
    let [org, kind, id, project, registration] = key(binding);
    let status: Option<Option<String>> = transaction
        .query_row(
            "SELECT status FROM provider_links WHERE organization_id = ?1 AND owner_kind = ?2 \
             AND owner_id = ?3 AND project = ?4 AND registration = ?5 AND handle = ?6",
            params![org, kind, id, project, registration, handle],
            |row| row.get(0),
        )
        .optional()
        .map_err(failed)?;
    Ok(status
        .flatten()
        .and_then(|status| crate::domain::Status::parse(&status)))
}

fn holders(
    transaction: &Transaction<'_>,
    binding: &MirrorBinding,
    scope: &str,
    item: &str,
    handle: &str,
) -> Result<Vec<String>, StoreError> {
    let [org, kind, id, project, registration] = key(binding);
    let mut statement = transaction
        .prepare(
            "SELECT handle FROM provider_links \
             WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3 AND project = ?4 \
             AND registration = ?5 AND scope = ?6 AND item = ?7 AND shared = 1 AND handle <> ?8",
        )
        .map_err(failed)?;
    let handles = statement
        .query_map(
            params![org, kind, id, project, registration, scope, item, handle],
            |row| row.get(0),
        )
        .map_err(failed)?
        .collect::<Result<Vec<String>, _>>()
        .map_err(failed);
    handles
}

fn rescan(
    transaction: &Transaction<'_>,
    binding: &MirrorBinding,
    scope: &str,
) -> Result<bool, StoreError> {
    let [org, kind, id, project, registration] = key(binding);
    let changed = transaction
        .execute(
            "UPDATE provider_scopes SET epoch = epoch + 1, scanning = 1, scan_cursor = NULL \
             WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3 AND project = ?4 \
             AND registration = ?5 AND scope = ?6 AND source_version = ?7",
            params![
                org,
                kind,
                id,
                project,
                registration,
                scope,
                int(binding.version)?
            ],
        )
        .map_err(failed)?;
    transaction
        .execute(
            "DELETE FROM provider_scan_items \
             WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3 AND project = ?4 \
             AND registration = ?5 AND scope = ?6",
            params![org, kind, id, project, registration, scope],
        )
        .map_err(failed)?;
    Ok(changed == 1)
}

fn withdraw(
    transaction: &Transaction<'_>,
    binding: &MirrorBinding,
    handle: &str,
    at: i64,
    effect: &mut PageEffect,
) -> Result<Result<(), MirrorRefusal>, StoreError> {
    let Some(row) = link(transaction, binding, handle)? else {
        effect.skipped += 1;
        return Ok(Ok(()));
    };
    if !row.shared {
        effect.skipped += 1;
        return Ok(Ok(()));
    }
    let [org, kind, id, project, registration] = key(binding);
    transaction
        .execute(
            "UPDATE provider_links SET shared = 0, closed_at = ?7, status = NULL \
             WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3 AND project = ?4 \
             AND registration = ?5 AND handle = ?6",
            params![org, kind, id, project, registration, handle, at],
        )
        .map_err(failed)?;
    let issue = row
        .issue
        .ok_or_else(|| unreadable("shared link without issue"))?;
    if let Some(stored) = read_id(transaction, &binding.owner, &issue)? {
        if let Ok(change) = stored.take_from_provider(
            stored.version,
            ProviderFields::withdrawn(),
            None,
            at.max(stored.updated_at),
        ) {
            let entries = tracker_entries(&issue, &change);
            if commit_in(transaction, &binding.owner, stored.version, change, entries)?.is_err() {
                return Ok(Err(MirrorRefusal::Stale));
            }
        }
    }
    effect.withdrawn.push(issue);
    Ok(Ok(()))
}

struct Adoption {
    issue: IssueId,
    number: i64,
    closed: Option<bool>,
}

fn adoption(
    transaction: &Transaction<'_>,
    binding: &MirrorBinding,
    scope: &str,
    native: Option<&str>,
) -> Result<Option<Adoption>, StoreError> {
    let Some(number) =
        github_number(&binding.registration, native).and_then(|number| i64::try_from(number).ok())
    else {
        return Ok(None);
    };
    let [org, kind, id, project, registration] = key(binding);
    let row: Option<(String, Option<String>)> = transaction
        .query_row(
            "SELECT issue, seen FROM provider_adoptions \
             WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3 AND project = ?4 \
             AND registration = ?5 AND scope = ?6 AND number = ?7 AND closed_at IS NULL",
            params![org, kind, id, project, registration, scope, number],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(failed)?;
    row.map(|(issue, seen)| {
        Ok(Adoption {
            issue: IssueId::new(&issue).map_err(|_| unreadable("adopted issue"))?,
            number,
            closed: match seen.as_deref() {
                Some("open") => Some(false),
                Some("closed") => Some(true),
                _ => None,
            },
        })
    })
    .transpose()
}

fn adopt(
    transaction: &Transaction<'_>,
    binding: &MirrorBinding,
    scope: &str,
    adoption: &Adoption,
    fields: &ProviderFields,
    at: i64,
) -> Result<Result<(), MirrorRefusal>, StoreError> {
    let [org, kind, id, project, registration] = key(binding);
    transaction
        .execute(
            "DELETE FROM provider_adoptions \
             WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3 AND project = ?4 \
             AND registration = ?5 AND scope = ?6 AND number = ?7",
            params![org, kind, id, project, registration, scope, adoption.number],
        )
        .map_err(failed)?;
    let Some(stored) = read_id(transaction, &binding.owner, &adoption.issue)? else {
        return Ok(Err(MirrorRefusal::Stale));
    };
    let taken = stored.take_from_provider(
        stored.version,
        fields.clone(),
        adoption
            .closed
            .filter(|closed| *closed == fields.status.is_closed())
            .map(|_| fields.status),
        at.max(stored.updated_at),
    );
    if let Ok(change) = taken {
        let entries = tracker_entries(&adoption.issue, &change);
        if commit_in(transaction, &binding.owner, stored.version, change, entries)?.is_err() {
            return Ok(Err(MirrorRefusal::Stale));
        }
    }
    Ok(Ok(()))
}

fn close_adoptions(
    transaction: &Transaction<'_>,
    binding: &MirrorBinding,
    scope: &str,
    at: i64,
    effect: &mut PageEffect,
) -> Result<Result<(), MirrorRefusal>, StoreError> {
    let [org, kind, id, project, registration] = key(binding);
    let open: Vec<String> = {
        let mut statement = transaction
            .prepare(
                "SELECT issue FROM provider_adoptions \
                 WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3 AND project = ?4 \
                 AND registration = ?5 AND scope = ?6 AND closed_at IS NULL",
            )
            .map_err(failed)?;
        let rows = statement
            .query_map(
                params![org, kind, id, project, registration, scope],
                |row| row.get(0),
            )
            .map_err(failed)?
            .collect::<Result<Vec<String>, _>>()
            .map_err(failed)?;
        rows
    };
    transaction
        .execute(
            "UPDATE provider_adoptions SET closed_at = ?7 \
             WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3 AND project = ?4 \
             AND registration = ?5 AND scope = ?6 AND closed_at IS NULL",
            params![org, kind, id, project, registration, scope, at],
        )
        .map_err(failed)?;
    for issue in open {
        let issue = IssueId::new(&issue).map_err(|_| unreadable("adopted issue"))?;
        if let Some(stored) = read_id(transaction, &binding.owner, &issue)? {
            if let Ok(change) = stored.take_from_provider(
                stored.version,
                ProviderFields::withdrawn(),
                None,
                at.max(stored.updated_at),
            ) {
                let entries = tracker_entries(&issue, &change);
                if commit_in(transaction, &binding.owner, stored.version, change, entries)?.is_err()
                {
                    return Ok(Err(MirrorRefusal::Stale));
                }
            }
        }
        effect.withdrawn.push(issue);
    }
    Ok(Ok(()))
}

fn tracker_entries(issue: &IssueId, change: &crate::domain::Change) -> Vec<Entry> {
    change
        .events
        .iter()
        .map(|event| Entry {
            id: EntryId::mint(),
            issue: issue.clone(),
            at: change.issue.updated_at,
            author: Actor::Tracker(ExternalSource::Provider),
            kind: EntryKind::Event(event.clone()),
        })
        .collect()
}

fn displace(
    transaction: &Transaction<'_>,
    binding: &MirrorBinding,
    scope: &str,
    item: &str,
    handle: &str,
    at: i64,
    effect: &mut PageEffect,
) -> Result<Result<(), MirrorRefusal>, StoreError> {
    for other in holders(transaction, binding, scope, item, handle)? {
        if let Err(refused) = withdraw(transaction, binding, &other, at, effect)? {
            return Ok(Err(refused));
        }
    }
    Ok(Ok(()))
}

#[allow(clippy::too_many_arguments)]
fn place(
    transaction: &Transaction<'_>,
    binding: &MirrorBinding,
    page: &MirrorPage,
    handle: &str,
    item: &str,
    version: &str,
    issue: Option<&IssueId>,
    shared: bool,
    extras: Option<&crate::application::MirrorExtras>,
    effect: &mut PageEffect,
) -> Result<(), StoreError> {
    let before = link(transaction, binding, handle)?;
    if let Some(before) = before.as_ref().filter(|before| before.scope != page.scope) {
        if rescan(transaction, binding, &before.scope)? {
            effect.rescans.push(before.scope.clone());
        }
    }
    let [org, kind, id, project, registration] = key(binding);
    let native = extras.and_then(|extras| extras.native.clone());
    if native
        .as_ref()
        .is_some_and(|native| native.len() > NATIVE_MAX_BYTES)
    {
        return Err(StoreError::Unavailable);
    }
    let url = extras.and_then(|extras| extras.url.clone());
    let state = extras.and_then(|extras| extras.state.clone());
    let status = extras
        .and_then(|extras| extras.status)
        .map(|status| status.as_str());
    let keep_extras = extras.is_none();
    transaction
        .execute(
            "INSERT INTO provider_links (organization_id, owner_kind, owner_id, project, registration, \
             handle, issue, scope, item, version, native, url, shared, closed_at, state, status) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, \
             CASE WHEN ?13 THEN NULL ELSE ?14 END, ?16, ?17) \
             ON CONFLICT (organization_id, owner_kind, owner_id, project, registration, handle) \
             DO UPDATE SET issue = coalesce(excluded.issue, issue), scope = excluded.scope, \
             item = excluded.item, version = excluded.version, \
             native = CASE WHEN ?15 THEN native ELSE excluded.native END, \
             url = CASE WHEN ?15 THEN url ELSE excluded.url END, \
             state = CASE WHEN ?15 THEN state ELSE excluded.state END, \
             status = CASE WHEN ?15 THEN status ELSE excluded.status END, \
             shared = CASE WHEN ?15 THEN shared ELSE excluded.shared END, \
             closed_at = CASE WHEN ?15 THEN closed_at ELSE excluded.closed_at END",
            params![
                org,
                kind,
                id,
                project,
                registration,
                handle,
                issue.map(IssueId::as_str),
                page.scope,
                item,
                version,
                native,
                url,
                shared,
                page.at,
                keep_extras,
                state,
                status
            ],
        )
        .map_err(failed)?;
    Ok(())
}

fn stage(
    transaction: &Transaction<'_>,
    binding: &MirrorBinding,
    page: &MirrorPage,
    handle: &str,
) -> Result<(), StoreError> {
    let [org, kind, id, project, registration] = key(binding);
    transaction
        .execute(
            "INSERT OR IGNORE INTO provider_scan_items (organization_id, owner_kind, owner_id, \
             project, registration, scope, epoch, handle) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                org,
                kind,
                id,
                project,
                registration,
                page.scope,
                int(page.epoch)?,
                handle
            ],
        )
        .map_err(failed)?;
    Ok(())
}

fn swap_scan(
    transaction: &Transaction<'_>,
    binding: &MirrorBinding,
    page: &MirrorPage,
    effect: &mut PageEffect,
) -> Result<Result<(), MirrorRefusal>, StoreError> {
    let [org, kind, id, project, registration] = key(binding);
    let unlisted: Vec<String> = {
        let mut statement = transaction
            .prepare(
                "SELECT l.handle FROM provider_links l \
                 WHERE l.organization_id = ?1 AND l.owner_kind = ?2 AND l.owner_id = ?3 \
                 AND l.project = ?4 AND l.registration = ?5 AND l.scope = ?6 AND l.shared = 1 \
                 AND NOT EXISTS (SELECT 1 FROM provider_scan_items s \
                   WHERE s.organization_id = l.organization_id AND s.owner_kind = l.owner_kind \
                   AND s.owner_id = l.owner_id AND s.project = l.project \
                   AND s.registration = l.registration AND s.scope = l.scope \
                   AND s.epoch = ?7 AND s.handle = l.handle)",
            )
            .map_err(failed)?;
        let rows = statement
            .query_map(
                params![
                    org,
                    kind,
                    id,
                    project,
                    registration,
                    page.scope,
                    int(page.epoch)?
                ],
                |row| row.get(0),
            )
            .map_err(failed)?
            .collect::<Result<Vec<String>, _>>()
            .map_err(failed)?;
        rows
    };
    for handle in unlisted {
        if let Err(refused) = withdraw(transaction, binding, &handle, page.at, effect)? {
            return Ok(Err(refused));
        }
    }
    if let Err(refused) = close_adoptions(transaction, binding, &page.scope, page.at, effect)? {
        return Ok(Err(refused));
    }
    transaction
        .execute(
            "DELETE FROM provider_scan_items \
             WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3 AND project = ?4 \
             AND registration = ?5 AND scope = ?6",
            params![org, kind, id, project, registration, page.scope],
        )
        .map_err(failed)?;
    Ok(Ok(()))
}

fn apply(
    transaction: &Transaction<'_>,
    binding: &MirrorBinding,
    page: &MirrorPage,
    write: &MirrorWrite,
    effect: &mut PageEffect,
) -> Result<Result<(), MirrorRefusal>, StoreError> {
    match write {
        MirrorWrite::Share {
            handle,
            item,
            version,
            extras,
            issue,
        } => {
            if let Err(refused) = displace(
                transaction,
                binding,
                &page.scope,
                item,
                handle,
                page.at,
                effect,
            )? {
                return Ok(Err(refused));
            }
            let before = link(transaction, binding, handle)?;
            let moved = before.as_ref().is_some_and(|row| &row.version != version);
            let known = before.and_then(|row| row.issue);
            let id = match issue {
                Shared::Open { new, fields } => {
                    if known.is_some() {
                        return Ok(Err(MirrorRefusal::Stale));
                    }
                    if let Some(adopted) =
                        adoption(transaction, binding, &page.scope, extras.native.as_deref())?
                    {
                        if let Err(refused) =
                            adopt(transaction, binding, &page.scope, &adopted, fields, page.at)?
                        {
                            return Ok(Err(refused));
                        }
                        effect.followed += 1;
                        adopted.issue
                    } else if binding.registration == GITHUB_REGISTRATION
                        && fields.status.is_closed()
                    {
                        place(
                            transaction,
                            binding,
                            page,
                            handle,
                            item,
                            version,
                            None,
                            false,
                            Some(extras),
                            effect,
                        )?;
                        return Ok(Ok(()));
                    } else {
                        let new =
                            match github_reference(&binding.registration, extras.native.as_deref())
                            {
                                Some(reference) => (**new).clone().mirroring(reference),
                                None => (**new).clone(),
                            };
                        match insert_issue(transaction, &binding.owner, new)? {
                            Ok(opened) => {
                                effect.opened.push(opened.id.clone());
                                opened.id
                            }
                            Err(_) => return Ok(Err(MirrorRefusal::Stale)),
                        }
                    }
                }
                Shared::Follow { issue, fields } => {
                    if known.as_ref() != Some(issue) {
                        return Ok(Err(MirrorRefusal::Stale));
                    }
                    let Some(stored) = read_id(transaction, &binding.owner, issue)? else {
                        return Ok(Err(MirrorRefusal::Stale));
                    };
                    let now = page.at.max(stored.updated_at);
                    let seen = seen_status(transaction, binding, handle)?;
                    let taken =
                        stored.take_from_provider(stored.version, (**fields).clone(), seen, now);
                    let change = match taken {
                        Err(IssueRefusal::Unchanged) if moved => {
                            stored.renewed(stored.version).ok()
                        }
                        taken => taken.ok(),
                    };
                    if let Some(change) = change {
                        let entries = tracker_entries(issue, &change);
                        if commit_in(transaction, &binding.owner, stored.version, change, entries)?
                            .is_err()
                        {
                            return Ok(Err(MirrorRefusal::Stale));
                        }
                    }
                    effect.followed += 1;
                    issue.clone()
                }
            };
            place(
                transaction,
                binding,
                page,
                handle,
                item,
                version,
                Some(&id),
                true,
                Some(extras),
                effect,
            )?;
        }
        MirrorWrite::Place {
            handle,
            item,
            version,
        } => {
            let known = link(transaction, binding, handle)?;
            let shared = known.as_ref().is_some_and(|row| row.shared);
            if let Err(refused) = displace(
                transaction,
                binding,
                &page.scope,
                item,
                handle,
                page.at,
                effect,
            )? {
                return Ok(Err(refused));
            }
            place(
                transaction,
                binding,
                page,
                handle,
                item,
                version,
                None,
                shared,
                None,
                effect,
            )?;
        }
        MirrorWrite::Withdraw {
            handle,
            item,
            version,
        } => {
            if let Err(refused) = displace(
                transaction,
                binding,
                &page.scope,
                item,
                handle,
                page.at,
                effect,
            )? {
                return Ok(Err(refused));
            }
            if let Err(refused) = withdraw(transaction, binding, handle, page.at, effect)? {
                return Ok(Err(refused));
            }
            if link(transaction, binding, handle)?.is_some() {
                place(
                    transaction,
                    binding,
                    page,
                    handle,
                    item,
                    version,
                    None,
                    false,
                    Some(&crate::application::MirrorExtras {
                        native: None,
                        url: None,
                        state: None,
                        status: None,
                    }),
                    effect,
                )?;
            }
        }
        MirrorWrite::Remove { handle } => {
            let here =
                link(transaction, binding, handle)?.is_some_and(|row| row.scope == page.scope);
            if !here {
                effect.skipped += 1;
            } else if let Err(refused) = withdraw(transaction, binding, handle, page.at, effect)? {
                return Ok(Err(refused));
            }
        }
    }
    if page.scan {
        stage(transaction, binding, page, write.handle())?;
    }
    Ok(Ok(()))
}

fn rename_repository(
    transaction: &Transaction<'_>,
    binding: &MirrorBinding,
    page: &MirrorPage,
) -> Result<(), StoreError> {
    let Some(repository) = page.writes.iter().rev().find_map(|write| match write {
        MirrorWrite::Share { extras, .. } => {
            github_reference(&binding.registration, extras.native.as_deref())
                .map(|reference| reference.repo().to_string())
        }
        _ => None,
    }) else {
        return Ok(());
    };
    let [org, kind, id, project, _] = key(binding);
    transaction
        .execute(
            "UPDATE project_sources SET repo_name = ?5 \
             WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3 AND project = ?4 \
             AND kind = 'github' AND source_version = ?6 AND 'repository-' || repo_id = ?7 \
             AND repo_name IS NOT ?5",
            params![
                org,
                kind,
                id,
                project,
                repository,
                int(binding.version)?,
                page.scope
            ],
        )
        .map_err(failed)?;
    Ok(())
}

fn commit_page(
    connection: &mut Connection,
    binding: &MirrorBinding,
    page: &MirrorPage,
) -> Result<Result<PageEffect, MirrorRefusal>, StoreError> {
    let transaction = begin(connection)?;
    if !current(&transaction, binding)? {
        return Ok(Err(MirrorRefusal::Fenced));
    }
    let Some(scope) = scope_row(&transaction, binding, &page.scope)? else {
        return Ok(Err(MirrorRefusal::Fenced));
    };
    if scope.epoch != page.epoch
        || scope.scanning != page.scan
        || scope.next_from() != page.from.as_deref()
    {
        return Ok(Err(MirrorRefusal::Fenced));
    }
    let mut effect = PageEffect::default();
    for write in &page.writes {
        if let Err(refused) = apply(&transaction, binding, page, write, &mut effect)? {
            return Ok(Err(refused));
        }
    }
    rename_repository(&transaction, binding, page)?;
    let finished_scan = page.scan && !page.more;
    if finished_scan {
        if let Err(refused) = swap_scan(&transaction, binding, page, &mut effect)? {
            return Ok(Err(refused));
        }
    }
    let [org, kind, id, project, registration] = key(binding);
    let (cursor_sql, args) = if !page.scan {
        ("cursor = ?7", page.next.clone())
    } else if finished_scan {
        (
            "cursor = ?7, scanning = 0, scan_cursor = NULL",
            page.next.clone(),
        )
    } else {
        ("scan_cursor = ?7", page.next.clone())
    };
    transaction
        .execute(
            &format!(
                "UPDATE provider_scopes SET {cursor_sql} \
                 WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3 AND project = ?4 \
                 AND registration = ?5 AND scope = ?6"
            ),
            params![org, kind, id, project, registration, page.scope, args],
        )
        .map_err(failed)?;
    transaction.commit().map_err(failed)?;
    Ok(Ok(effect))
}

fn json_list(values: &[String]) -> String {
    serde_json::to_string(values).unwrap_or_else(|_| "[]".to_owned())
}

fn set_scopes(
    connection: &mut Connection,
    binding: &MirrorBinding,
    attested: &[String],
    at: i64,
) -> Result<Result<ScopeSet, MirrorRefusal>, StoreError> {
    let transaction = begin(connection)?;
    if !current(&transaction, binding)? {
        return Ok(Err(MirrorRefusal::Fenced));
    }
    let [org, kind, id, project, registration] = key(binding);
    let version = int(binding.version)?;
    transaction
        .execute(
            "DELETE FROM provider_scan_items \
             WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3 AND project = ?4 \
             AND (registration <> ?5 OR scope IN (SELECT scope FROM provider_scopes \
               WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3 AND project = ?4 \
               AND registration = ?5 AND source_version <> ?6) \
             OR scope NOT IN (SELECT value FROM json_each(?7)))",
            params![
                org,
                kind,
                id,
                project,
                registration,
                version,
                json_list(attested)
            ],
        )
        .map_err(failed)?;
    transaction
        .execute(
            "DELETE FROM provider_scopes \
             WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3 AND project = ?4 \
             AND (registration <> ?5 OR source_version <> ?6 \
             OR scope NOT IN (SELECT value FROM json_each(?7)))",
            params![
                org,
                kind,
                id,
                project,
                registration,
                version,
                json_list(attested)
            ],
        )
        .map_err(failed)?;
    let mut effect = PageEffect::default();
    let released: Vec<(String, String)> = {
        let mut statement = transaction
            .prepare(
                "SELECT registration, handle FROM provider_links \
                 WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3 \
                 AND project = ?4 AND shared = 1 \
                 AND (registration <> ?5 OR scope NOT IN (SELECT value FROM json_each(?6)))",
            )
            .map_err(failed)?;
        let rows = statement
            .query_map(
                params![org, kind, id, project, registration, json_list(attested)],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(failed)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(failed)?;
        rows
    };
    for (other, handle) in released {
        let holder = MirrorBinding {
            registration: other,
            ..binding.clone()
        };
        if let Err(refused) = withdraw(&transaction, &holder, &handle, at, &mut effect)? {
            return Ok(Err(refused));
        }
    }
    let pending: Vec<(String, String)> = {
        let mut statement = transaction
            .prepare(
                "SELECT DISTINCT registration, scope FROM provider_adoptions \
                 WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3 \
                 AND project = ?4 AND closed_at IS NULL \
                 AND (registration <> ?5 OR scope NOT IN (SELECT value FROM json_each(?6)))",
            )
            .map_err(failed)?;
        let rows = statement
            .query_map(
                params![org, kind, id, project, registration, json_list(attested)],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(failed)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(failed)?;
        rows
    };
    for (other, scope) in pending {
        let holder = MirrorBinding {
            registration: other,
            ..binding.clone()
        };
        if let Err(refused) = close_adoptions(&transaction, &holder, &scope, at, &mut effect)? {
            return Ok(Err(refused));
        }
    }
    for scope in attested {
        transaction
            .execute(
                "INSERT OR IGNORE INTO provider_scopes (organization_id, owner_kind, owner_id, \
                 project, registration, scope, source_version, epoch, cursor, scanning, scan_cursor) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, NULL, 1, NULL)",
                params![org, kind, id, project, registration, scope, int(binding.version)?],
            )
            .map_err(failed)?;
    }
    let rows = scope_rows(&transaction, binding)?;
    transaction.commit().map_err(failed)?;
    Ok(Ok(ScopeSet {
        rows,
        withdrawn: effect.withdrawn.len(),
    }))
}

impl MirrorStore for LocalIssueStore {
    fn mirror_scopes(
        &self,
        binding: MirrorBinding,
        attested: Vec<String>,
        at: i64,
    ) -> IssueFuture<'_, Result<ScopeSet, MirrorRefusal>> {
        self.run(move |connection| set_scopes(connection, &binding, &attested, at))
    }

    fn mirror_links(
        &self,
        binding: MirrorBinding,
        handles: Vec<String>,
    ) -> IssueFuture<'_, Vec<MirrorLinkRow>> {
        self.run(move |connection| {
            let mut rows = Vec::new();
            for handle in &handles {
                if let Some(row) = link(connection, &binding, handle)? {
                    rows.push(row);
                }
            }
            Ok(rows)
        })
    }

    fn commit_mirror_page(
        &self,
        binding: MirrorBinding,
        page: MirrorPage,
    ) -> IssueFuture<'_, Result<PageEffect, MirrorRefusal>> {
        self.run(move |connection| commit_page(connection, &binding, &page))
    }

    fn mirror_synced(
        &self,
        binding: MirrorBinding,
        outcome: SyncOutcome,
        at: i64,
    ) -> IssueFuture<'_, Result<(), MirrorRefusal>> {
        self.run(move |connection| {
            let transaction = begin(connection)?;
            if !current(&transaction, &binding)? {
                return Ok(Err(MirrorRefusal::Fenced));
            }
            let [org, kind, id, project, _] = key(&binding);
            transaction
                .execute(
                    "UPDATE project_sources SET outcome = ?5, attempted_at = ?6, \
                     synced_at = CASE WHEN ?7 THEN ?6 ELSE synced_at END \
                     WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3 AND project = ?4",
                    params![
                        org,
                        kind,
                        id,
                        project,
                        outcome.as_str(),
                        at,
                        outcome == SyncOutcome::Complete
                    ],
                )
                .map_err(failed)?;
            transaction.commit().map_err(failed)?;
            Ok(Ok(()))
        })
    }

    fn mirror_cards(
        &self,
        binding: MirrorBinding,
        limit: usize,
    ) -> IssueFuture<'_, (Vec<MirrorCard>, bool)> {
        self.run(move |connection| {
            let [org, kind, id, project, registration] = key(&binding);
            let rows: Vec<(String, Option<String>)> = {
                let mut statement = connection
                    .prepare(
                        "SELECT issue, state FROM provider_links \
                         WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3 \
                         AND project = ?4 AND registration = ?5 AND shared = 1 \
                         ORDER BY rowid LIMIT ?6",
                    )
                    .map_err(failed)?;
                let rows = statement
                    .query_map(
                        params![org, kind, id, project, registration, int(limit as u64 + 1)?],
                        |row| Ok((row.get(0)?, row.get(1)?)),
                    )
                    .map_err(failed)?
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(failed)?;
                rows
            };
            let more = rows.len() > limit;
            let mut cards = Vec::with_capacity(rows.len().min(limit));
            for (issue, state) in rows.into_iter().take(limit) {
                let issue = IssueId::new(&issue).map_err(|_| unreadable("link issue"))?;
                if let Some(issue) = read_id(connection, &binding.owner, &issue)? {
                    cards.push(MirrorCard { issue, state });
                }
            }
            Ok((cards, more))
        })
    }

    fn mirror_card(
        &self,
        binding: MirrorBinding,
        issue: IssueId,
    ) -> IssueFuture<'_, Option<MirrorCard>> {
        self.run(move |connection| {
            let [org, kind, id, project, registration] = key(&binding);
            let state: Option<Option<String>> = connection
                .query_row(
                    "SELECT state FROM provider_links \
                     WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3 \
                     AND project = ?4 AND registration = ?5 AND shared = 1 AND issue = ?6",
                    params![org, kind, id, project, registration, issue.as_str()],
                    |row| row.get(0),
                )
                .optional()
                .map_err(failed)?;
            let Some(state) = state else {
                return Ok(None);
            };
            Ok(read_id(connection, &binding.owner, &issue)?
                .map(|issue| MirrorCard { issue, state }))
        })
    }

    fn restart_scan(
        &self,
        binding: MirrorBinding,
        scope: String,
        epoch: u64,
    ) -> IssueFuture<'_, Result<ScopeRow, MirrorRefusal>> {
        self.run(move |connection| {
            let transaction = begin(connection)?;
            if !current(&transaction, &binding)? {
                return Ok(Err(MirrorRefusal::Fenced));
            }
            match scope_row(&transaction, &binding, &scope)? {
                Some(row) if row.epoch == epoch => {}
                _ => return Ok(Err(MirrorRefusal::Fenced)),
            }
            rescan(&transaction, &binding, &scope)?;
            let row = scope_row(&transaction, &binding, &scope)?.ok_or(StoreError::Unavailable)?;
            transaction.commit().map_err(failed)?;
            Ok(Ok(row))
        })
    }
}

#[cfg(test)]
#[path = "../../tests/infrastructure/mirrors.rs"]
mod tests;

#[cfg(test)]
#[path = "../../tests/infrastructure/cutover.rs"]
mod cutover_tests;

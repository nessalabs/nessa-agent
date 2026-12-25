use super::*;
use crate::agents::application::{AgentCredentialKind, AgentCredentialSource};
use crate::agents::domain::accounts::AccountState;
use nessa_types::agents::launch::{OpeningLease, OpeningPurpose};
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct World {
    rows: Vec<(AgentAccount, ())>,
    changes: Vec<AccountEvidence>,
    fail_record: bool,
    defaults: Vec<(PrincipalId, AgentId, AgentAccountId)>,
    folders: BTreeSet<(AgentId, AgentAccountId)>,
    folder_at_insert: Vec<bool>,
    fail_insert: bool,
    processes: std::collections::BTreeMap<i64, Recorded>,
    next_sequence: i64,
    keys: std::collections::BTreeMap<(AgentId, AgentAccountId), Vec<u8>>,
    /// Every key written or deleted, in order: `None` is a delete.
    key_writes: Vec<Option<Vec<u8>>>,
    fail_key_write: bool,
    renamed_during_a_key_write: bool,
    fail_key_delete: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Recorded {
    agent: AgentId,
    account: AgentAccountId,
    purpose: &'static str,
    run: String,
    spawned: Option<(u32, u64)>,
}

impl World {
    fn record(&mut self, evidence: AccountEvidence) -> Result<(), AccountStoreFailed> {
        if self.fail_record {
            return Err(AccountStoreFailed);
        }
        self.changes.push(evidence);
        Ok(())
    }

    fn added_request(&self, owner: &PrincipalId, request_id: &str) -> Option<AddedRequest> {
        self.changes
            .iter()
            .find_map(|evidence| match &evidence.change {
                AccountChange::Added {
                    label,
                    kind,
                    request_id: asked,
                } if &evidence.by.principal == owner && asked == request_id => Some(AddedRequest {
                    agent: evidence.agent,
                    label: label.clone(),
                    kind: *kind,
                    account: evidence.account.clone(),
                    row: self
                        .rows
                        .iter()
                        .find(|(row, _)| {
                            row.agent() == evidence.agent && row.id() == &evidence.account
                        })
                        .map(|(row, _)| row.clone()),
                }),
                _ => None,
            })
    }
}

#[derive(Clone, Default)]
struct Shared(Arc<Mutex<World>>);

impl Shared {
    fn world(&self) -> std::sync::MutexGuard<'_, World> {
        self.0.lock().expect("world")
    }
}

impl AgentAccountStore for Shared {
    fn seed_defaults(
        &self,
        agents: &[AgentId],
        label: &AccountLabel,
    ) -> Result<(), AccountStoreFailed> {
        let mut world = self.world();
        for &agent in agents {
            let present = world
                .rows
                .iter()
                .any(|(row, _)| row.agent() == agent && row.id().is_default());
            if !present {
                world
                    .rows
                    .push((AgentAccount::default_of(agent, label.clone()), ()));
            }
        }
        Ok(())
    }

    fn visible(
        &self,
        owner: &PrincipalId,
        agents: &[AgentId],
    ) -> Result<Vec<AccountView>, AccountStoreFailed> {
        let world = self.world();
        let mut views = Vec::new();
        for &agent in agents {
            for (row, _) in &world.rows {
                let mine = row.owner().is_none_or(|made_by| made_by == owner);
                if row.agent() == agent && mine {
                    let is_default = world
                        .defaults
                        .iter()
                        .any(|(person, of, id)| person == owner && *of == agent && id == row.id());
                    views.push(AccountView {
                        account: row.clone(),
                        is_default,
                    });
                }
            }
        }
        Ok(views)
    }

    fn found(
        &self,
        agent: AgentId,
        id: &AgentAccountId,
    ) -> Result<Option<AgentAccount>, AccountStoreFailed> {
        Ok(self
            .world()
            .rows
            .iter()
            .find(|(row, _)| row.agent() == agent && row.id() == id)
            .map(|(row, _)| row.clone()))
    }

    fn row(
        &self,
        owner: &PrincipalId,
        agent: AgentId,
        id: &AgentAccountId,
    ) -> Result<Option<AgentAccount>, AccountStoreFailed> {
        Ok(self
            .world()
            .rows
            .iter()
            .find(|(row, _)| {
                row.agent() == agent
                    && row.id() == id
                    && row.owner().is_none_or(|made_by| made_by == owner)
            })
            .map(|(row, _)| row.clone()))
    }

    fn added_by(
        &self,
        owner: &PrincipalId,
        request_id: &str,
    ) -> Result<Option<AddedRequest>, AccountStoreFailed> {
        Ok(self.world().added_request(owner, request_id))
    }

    fn insert(
        &self,
        account: &AgentAccount,
        evidence: &AccountEvidence,
    ) -> Result<Inserted, AccountStoreFailed> {
        let mut world = self.world();
        let has_folder = world
            .folders
            .contains(&(account.agent(), account.id().clone()));
        world.folder_at_insert.push(has_folder);
        if world.fail_insert {
            return Err(AccountStoreFailed);
        }
        let AccountChange::Added { request_id, .. } = &evidence.change else {
            return Err(AccountStoreFailed);
        };
        if let Some(made) = world.added_request(&evidence.by.principal, request_id) {
            return Ok(Inserted::RequestUsed(made));
        }
        let taken = world.rows.iter().any(|(row, _)| {
            row.agent() == account.agent()
                && row.owner() == account.owner()
                && row.label() == account.label()
        });
        if taken {
            return Ok(Inserted::LabelTaken);
        }
        world.record(evidence.clone())?;
        world.rows.push((account.clone(), ()));
        Ok(Inserted::Committed)
    }

    fn rename(
        &self,
        by: &ChangedBy,
        agent: AgentId,
        id: &AgentAccountId,
        label: &AccountLabel,
        expected_revision: u64,
    ) -> Result<Renamed, AccountStoreFailed> {
        let owner = &by.principal;
        let mut world = self.world();
        let Some(index) = world.rows.iter().position(|(row, _)| {
            row.agent() == agent
                && row.id() == id
                && row.owner().is_none_or(|made_by| made_by == owner)
        }) else {
            return Ok(Renamed::NotFound);
        };
        let row = world.rows[index].0.clone();
        if row.revision() != expected_revision {
            return Ok(Renamed::RevisionMoved(row.revision()));
        }
        let renamed = row.renamed(label.clone());
        world.record(AccountEvidence {
            by: by.clone(),
            agent,
            account: id.clone(),
            change: AccountChange::Renamed {
                before: row.label().clone(),
                after: label.clone(),
                revision: renamed.revision(),
            },
        })?;
        world.rows[index].0 = renamed.clone();
        Ok(Renamed::Committed(renamed))
    }

    fn set_default(
        &self,
        by: &ChangedBy,
        agent: AgentId,
        id: &AgentAccountId,
    ) -> Result<DefaultSet, AccountStoreFailed> {
        let owner = &by.principal;
        let mut world = self.world();
        let Some((row, _)) = world.rows.iter().find(|(row, _)| {
            row.agent() == agent
                && row.id() == id
                && row.owner().is_none_or(|made_by| made_by == owner)
        }) else {
            return Ok(DefaultSet::NotFound);
        };
        if row.state() != AccountState::Active {
            return Ok(DefaultSet::NotActive);
        }
        let before = world
            .defaults
            .iter()
            .find(|(person, of, _)| person == owner && *of == agent)
            .map(|(_, _, id)| id.clone());
        world.record(AccountEvidence {
            by: by.clone(),
            agent,
            account: id.clone(),
            change: AccountChange::DefaultChosen { before },
        })?;
        world
            .defaults
            .retain(|(person, of, _)| !(person == owner && *of == agent));
        world.defaults.push((owner.clone(), agent, id.clone()));
        Ok(DefaultSet::Committed)
    }

    fn key_set_by(
        &self,
        owner: &PrincipalId,
        request_id: &str,
    ) -> Result<Option<KeyRequest>, AccountStoreFailed> {
        let world = self.world();
        Ok(world
            .changes
            .iter()
            .find_map(|evidence| match &evidence.change {
                AccountChange::KeySet {
                    request_id: asked,
                    fingerprint,
                    ..
                } if &evidence.by.principal == owner && asked == request_id => Some(KeyRequest {
                    agent: evidence.agent,
                    account: evidence.account.clone(),
                    fingerprint: fingerprint.clone(),
                    row: world
                        .rows
                        .iter()
                        .find(|(row, _)| {
                            row.agent() == evidence.agent && row.id() == &evidence.account
                        })
                        .map(|(row, _)| row.clone()),
                }),
                _ => None,
            }))
    }

    fn set_key(
        &self,
        by: &ChangedBy,
        agent: AgentId,
        id: &AgentAccountId,
        expected_revision: u64,
        request_id: &str,
        fingerprint: &str,
    ) -> Result<KeySet, AccountStoreFailed> {
        let owner = &by.principal;
        let mut world = self.world();
        let Some(index) = world.rows.iter().position(|(row, _)| {
            row.agent() == agent
                && row.id() == id
                && row.owner().is_none_or(|made_by| made_by == owner)
        }) else {
            return Ok(KeySet::NotFound);
        };
        let row = world.rows[index].0.clone();
        if row.state() != AccountState::Active {
            return Ok(KeySet::NotActive);
        }
        if row.revision() != expected_revision {
            return Ok(KeySet::RevisionMoved(row.revision()));
        }
        if row.kind() != AccountKind::ApiKey {
            return Ok(KeySet::NotApiKey);
        }
        let keyed = row.keyed();
        world.record(AccountEvidence {
            by: by.clone(),
            agent,
            account: id.clone(),
            change: AccountChange::KeySet {
                request_id: request_id.to_owned(),
                revision: keyed.revision(),
                fingerprint: fingerprint.to_owned(),
            },
        })?;
        world.rows[index].0 = keyed.clone();
        Ok(KeySet::Committed(keyed))
    }

    fn mark_removing(
        &self,
        by: &ChangedBy,
        agent: AgentId,
        id: &AgentAccountId,
        expected_revision: u64,
    ) -> Result<MarkedRemoving, AccountStoreFailed> {
        let owner = &by.principal;
        let mut world = self.world();
        let Some(index) = world.rows.iter().position(|(row, _)| {
            row.agent() == agent
                && row.id() == id
                && row.owner().is_none_or(|made_by| made_by == owner)
        }) else {
            return Ok(MarkedRemoving::NotFound);
        };
        let row = world.rows[index].0.clone();
        if row.state() == AccountState::Removing {
            return Ok(MarkedRemoving::AlreadyRemoving(row));
        }
        if row.revision() != expected_revision {
            return Ok(MarkedRemoving::RevisionMoved(row.revision()));
        }
        let marked = row.marked_removing().expect("not default");
        world.record(AccountEvidence {
            by: by.clone(),
            agent,
            account: id.clone(),
            change: AccountChange::Removing {
                revision: marked.revision(),
            },
        })?;
        world.rows[index].0 = marked.clone();
        world
            .defaults
            .retain(|(_, of, account)| !(*of == agent && account == id));
        Ok(MarkedRemoving::Committed(marked))
    }

    fn removing(&self) -> Result<Vec<AgentAccount>, AccountStoreFailed> {
        Ok(self
            .world()
            .rows
            .iter()
            .filter(|(row, _)| row.state() == AccountState::Removing)
            .map(|(row, _)| row.clone())
            .collect())
    }

    fn delete_removed(
        &self,
        by: &ChangedBy,
        agent: AgentId,
        id: &AgentAccountId,
        logout: LogoutOutcome,
    ) -> Result<(), AccountStoreFailed> {
        let mut world = self.world();
        if world
            .processes
            .values()
            .any(|record| record.agent == agent && &record.account == id)
        {
            return Err(AccountStoreFailed);
        }
        let Some(index) = world.rows.iter().position(|(row, _)| {
            row.agent() == agent && row.id() == id && row.state() == AccountState::Removing
        }) else {
            return Ok(());
        };
        world.record(AccountEvidence {
            by: by.clone(),
            agent,
            account: id.clone(),
            change: AccountChange::Removed { logout },
        })?;
        world.rows.remove(index);
        Ok(())
    }

    fn added(&self) -> Result<Vec<(AgentId, AgentAccountId)>, AccountStoreFailed> {
        Ok(self
            .world()
            .rows
            .iter()
            .filter(|(row, _)| !row.id().is_default())
            .map(|(row, _)| (row.agent(), row.id().clone()))
            .collect())
    }
}

impl AccountProcessRecords for Shared {
    fn presence(
        &self,
        agent: AgentId,
        account: &AgentAccountId,
    ) -> Result<nessa_types::agents::accounts::AccountPresence, AccountStoreFailed> {
        use nessa_types::agents::accounts::AccountPresence;
        let world = self.world();
        Ok(
            match world
                .rows
                .iter()
                .find(|(row, _)| row.agent() == agent && row.id() == account)
            {
                None => AccountPresence::Gone,
                Some((row, _)) if row.state() == AccountState::Active => AccountPresence::Active,
                Some(_) => AccountPresence::Removing,
            },
        )
    }

    fn record(&self, record: &NewProcessRecord<'_>) -> Result<i64, AccountStoreFailed> {
        let mut world = self.world();
        world.next_sequence += 1;
        let sequence = world.next_sequence;
        world.processes.insert(
            sequence,
            Recorded {
                agent: record.agent,
                account: record.account.clone(),
                purpose: purpose_name(record.purpose),
                run: record.gateway_run.to_owned(),
                spawned: None,
            },
        );
        Ok(sequence)
    }

    fn spawned(&self, sequence: i64, group: u32, started: u64) -> Result<(), AccountStoreFailed> {
        let mut world = self.world();
        let record = world
            .processes
            .get_mut(&sequence)
            .ok_or(AccountStoreFailed)?;
        record.spawned = Some((group, started));
        Ok(())
    }

    fn forget(&self, sequence: i64) -> Result<(), AccountStoreFailed> {
        self.world().processes.remove(&sequence);
        Ok(())
    }

    fn left_by_other_runs(&self, run: &str) -> Result<Vec<ProcessRecord>, AccountStoreFailed> {
        Ok(self
            .world()
            .processes
            .iter()
            .filter(|(_, record)| record.run != run)
            .map(|(&sequence, record)| ProcessRecord {
                sequence,
                agent: record.agent,
                account: record.account.clone(),
                run: record.run.clone(),
                spawned: record.spawned,
            })
            .collect())
    }
}

/// Process groups by id: the start time of each leader still running, and
/// groups whose leader exited but whose members still run.
#[derive(Clone, Default)]
struct Groups(Arc<Mutex<GroupWorld>>);

#[derive(Default)]
struct GroupWorld {
    leaders: std::collections::BTreeMap<u32, u64>,
    orphaned: BTreeSet<u32>,
    ended: Vec<u32>,
    /// Groups that ignore the signal, as a process in uninterruptible I/O.
    stuck: BTreeSet<u32>,
    /// Runs while a group is being ended, before the end is answered.
    while_ending: Option<Box<dyn FnMut() + Send>>,
}

impl Groups {
    fn world(&self) -> std::sync::MutexGuard<'_, GroupWorld> {
        self.0.lock().expect("groups")
    }
}

impl ProcessGroups for Groups {
    fn started(&self, group: u32) -> Option<u64> {
        self.world().leaders.get(&group).copied()
    }
    fn boot(&self) -> Option<u64> {
        Some(7)
    }
    fn still_runs(&self, group: u32, started: u64) -> bool {
        let world = self.world();
        match world.leaders.get(&group) {
            Some(&leader) => leader == started,
            None => world.orphaned.contains(&group),
        }
    }
    fn end(&self, group: u32, _started: u64) -> GroupEnd {
        let while_ending = self.world().while_ending.take();
        if let Some(mut while_ending) = while_ending {
            while_ending();
        }
        let mut world = self.world();
        world.ended.push(group);
        if world.stuck.contains(&group) {
            return GroupEnd::Unconfirmed;
        }
        world.leaders.remove(&group);
        world.orphaned.remove(&group);
        GroupEnd::Gone
    }
}

impl AccountFolders for Shared {
    fn path(&self, agent: AgentId, id: &AgentAccountId) -> std::path::PathBuf {
        std::path::Path::new("/accounts")
            .join(agent.name())
            .join(id.as_str())
    }
    fn make(&self, agent: AgentId, id: &AgentAccountId) -> Result<(), FolderFailed> {
        self.world().folders.insert((agent, id.clone()));
        Ok(())
    }

    fn listed(&self) -> Result<Vec<FolderEntry>, FolderFailed> {
        Ok(self
            .world()
            .folders
            .iter()
            .map(|(agent, id)| FolderEntry {
                agent: *agent,
                id: id.clone(),
            })
            .collect())
    }

    fn delete(&self, agent: AgentId, id: &AgentAccountId) -> Result<(), FolderFailed> {
        self.world().folders.remove(&(agent, id.clone()));
        Ok(())
    }
}

impl AccountKeys for Shared {
    fn read(
        &self,
        agent: AgentId,
        id: &AgentAccountId,
    ) -> Result<Option<zeroize::Zeroizing<Vec<u8>>>, KeyFailed> {
        Ok(self
            .world()
            .keys
            .get(&(agent, id.clone()))
            .cloned()
            .map(zeroize::Zeroizing::new))
    }
    fn write(&self, agent: AgentId, id: &AgentAccountId, key: &[u8]) -> Result<(), KeyFailed> {
        let mut world = self.world();
        if world.fail_key_write {
            return Err(KeyFailed);
        }
        world.keys.insert((agent, id.clone()), key.to_vec());
        world.key_writes.push(Some(key.to_vec()));
        if world.renamed_during_a_key_write {
            let found = world.rows.iter_mut().find(|(row, ..)| row.id() == id);
            let row = &mut found.expect("the account").0;
            *row = row.renamed(AccountLabel::parse("Renamed").expect("label"));
        }
        Ok(())
    }
    fn delete(&self, agent: AgentId, id: &AgentAccountId) -> Result<(), KeyFailed> {
        let mut world = self.world();
        if world.fail_key_delete {
            return Err(KeyFailed);
        }
        world.keys.remove(&(agent, id.clone()));
        world.key_writes.push(None);
        Ok(())
    }
}

/// The owner manages their own accounts; anyone sees and chooses default;
/// only an admin renames it; nobody signs it in; a refused owner
/// (`blocked`) manages nothing.
struct Owners;

impl AgentAccountManagementPolicyEvaluator for Owners {
    fn may_manage(
        &self,
        caller: &AccountCaller,
        what: AccountManagement,
        facts: &AccountUseFacts,
    ) -> AccountUseDecision {
        let allowed = caller.active
            && match &facts.account_owner {
                Some(owner) => owner == &caller.principal,
                None => match what {
                    AccountManagement::Rename | AccountManagement::SignIn => caller.role == "admin",
                    _ => true,
                },
            };
        if allowed {
            AccountUseDecision::Allow
        } else {
            AccountUseDecision::Deny {
                policy_ids: Vec::new(),
            }
        }
    }
}

struct Counter(Mutex<u32>);

impl AccountIds for Counter {
    fn next(&self) -> AgentAccountId {
        let mut count = self.0.lock().expect("count");
        *count += 1;
        let letters: String = format!("{:0>10}", *count)
            .chars()
            .map(|digit| (b'a' + digit.to_digit(10).expect("digit") as u8) as char)
            .collect();
        AgentAccountId::parse(&format!("acct_{letters}")).expect("id")
    }
}

fn person(id: &str) -> PrincipalId {
    PrincipalId::new(id).expect("principal")
}

fn registry(shared: &Shared) -> AgentAccounts {
    registry_in_run(shared, &Groups::default(), "7/run-1")
}

#[path = "../../../../tests/agents/catalog_listing.rs"]
mod catalog_listing;
use catalog_listing::listing;

fn retire_all_but(catalog: &nessa_catalog::application::Catalog, kept: &[AgentId]) {
    catalog
        .publish(
            catalog.current().id().next(),
            nessa_types::agents::runtimes::CatalogRevision::new(2).expect("revision"),
            nessa_catalog::domain::CatalogSource::Baseline,
            listing(kept).current().members().clone(),
            nessa_catalog::domain::OverrideState::None,
        )
        .expect("publish");
}

fn registry_in_run(shared: &Shared, groups: &Groups, run: &str) -> AgentAccounts {
    registry_on(
        shared,
        groups,
        run,
        listing(&[AgentId::CLAUDE, AgentId::CODEX]),
    )
}

fn registry_on(
    shared: &Shared,
    groups: &Groups,
    run: &str,
    catalog: nessa_catalog::application::Catalog,
) -> AgentAccounts {
    let accounts = AgentAccounts::new(
        Box::new(shared.clone()),
        Box::new(Owners),
        Box::new(shared.clone()),
        Box::new(Counter(Mutex::new(shared.world().rows.len() as u32 * 100))),
        Arc::new(catalog),
        AdmissionParts {
            records: Box::new(shared.clone()),
            groups: Box::new(groups.clone()),
            gateway_run: run.to_owned(),
            now_ms: || 1_000,
        },
    )
    .with_keys(Arc::new(shared.clone()));
    accounts.start().expect("start");
    accounts
}

fn caller(id: &str) -> AccountCaller {
    AccountCaller {
        principal: person(id),
        role: "member".to_owned(),
        active: true,
        surface: format!("cred_{id}"),
    }
}

fn admin(id: &str) -> AccountCaller {
    AccountCaller {
        role: "admin".to_owned(),
        ..caller(id)
    }
}

fn add(owner: &str, agent: AgentId, label: &str, kind: AccountKind, request: &str) -> AddAccount {
    AddAccount {
        caller: caller(owner),
        agent,
        label: label.to_owned(),
        kind,
        request_id: request.to_owned(),
    }
}

#[test]
fn start_seeds_default_once_and_lists_it_first() {
    let shared = Shared::default();
    let accounts = registry(&shared);
    accounts.start().expect("second start");
    let listed = accounts.list(&caller("p1")).expect("list");
    let ids: Vec<_> = listed
        .iter()
        .map(|view| (view.account.agent(), view.account.id().as_str().to_owned()))
        .collect();
    assert_eq!(
        ids,
        vec![
            (AgentId::CLAUDE, "default".to_owned()),
            (AgentId::CODEX, "default".to_owned())
        ]
    );
}

#[test]
fn an_agent_listed_after_start_has_its_default_before_it_is_read() {
    use nessa_types::agents::launch::{LaunchIdentity, OpeningGate};
    let shared = Shared::default();
    let catalog = listing(&[AgentId::CLAUDE]);
    let accounts = Arc::new(registry_on(
        &shared,
        &Groups::default(),
        "7/run-1",
        catalog.clone(),
    ));
    retire_all_but(&catalog, &[AgentId::CLAUDE, AgentId::CODEX]);
    let gate = AccountGate(accounts.clone());
    assert!(gate
        .admit(
            &LaunchIdentity::default_of(AgentId::CODEX),
            OpeningPurpose::Turn
        )
        .is_ok());
    retire_all_but(
        &catalog,
        &[AgentId::CLAUDE, AgentId::CODEX, AgentId::OPENCODE],
    );
    let listed: Vec<_> = accounts
        .list(&caller("p1"))
        .expect("list")
        .iter()
        .map(|view| (view.account.agent(), view.account.id().as_str().to_owned()))
        .collect();
    assert_eq!(
        listed,
        vec![
            (AgentId::CLAUDE, "default".to_owned()),
            (AgentId::CODEX, "default".to_owned()),
            (AgentId::OPENCODE, "default".to_owned()),
        ]
    );
}

#[test]
fn a_folder_account_has_its_folder_before_its_row_commits() {
    let shared = Shared::default();
    let accounts = registry(&shared);
    let made = accounts
        .add(add(
            "p1",
            AgentId::CLAUDE,
            "Work",
            AccountKind::Folder,
            "r1",
        ))
        .expect("add");
    assert_eq!(shared.world().folder_at_insert, vec![true]);
    assert!(shared
        .world()
        .folders
        .contains(&(AgentId::CLAUDE, made.id().clone())));
    let listed = accounts.list(&caller("p1")).expect("list");
    assert_eq!(listed[1].account, made);
    assert!(accounts
        .list(&caller("p2"))
        .expect("list")
        .iter()
        .all(|view| view.account.id().is_default()));
}

#[test]
fn a_retry_answers_the_first_account_and_another_add_under_its_id_is_refused() {
    let shared = Shared::default();
    let accounts = registry(&shared);
    let first = accounts
        .add(add("p1", AgentId::CODEX, "Work", AccountKind::Folder, "r1"))
        .expect("add");
    let retry = accounts
        .add(add(
            "p1",
            AgentId::CODEX,
            " Work ",
            AccountKind::Folder,
            "r1",
        ))
        .expect("retry");
    assert_eq!(retry, first);
    assert_eq!(shared.world().folders.len(), 1);
    assert_eq!(
        accounts.add(add("p1", AgentId::CODEX, "Home", AccountKind::Folder, "r1")),
        Err(AccountCommandError::RequestReused)
    );
}

#[test]
fn a_refused_add_deletes_only_its_own_folder() {
    let shared = Shared::default();
    let accounts = registry(&shared);
    let kept = accounts
        .add(add(
            "p1",
            AgentId::CLAUDE,
            "Work",
            AccountKind::Folder,
            "r1",
        ))
        .expect("add");
    assert_eq!(
        accounts.add(add(
            "p1",
            AgentId::CLAUDE,
            "Work",
            AccountKind::Folder,
            "r2"
        )),
        Err(AccountCommandError::LabelTaken)
    );
    shared.world().fail_insert = true;
    assert_eq!(
        accounts.add(add(
            "p1",
            AgentId::CLAUDE,
            "Home",
            AccountKind::Folder,
            "r3"
        )),
        Err(AccountCommandError::Unavailable)
    );
    let folders: Vec<_> = shared.world().folders.iter().cloned().collect();
    assert_eq!(folders, vec![(AgentId::CLAUDE, kept.id().clone())]);
}

#[test]
fn a_kind_the_agent_does_not_offer_makes_no_folder() {
    let shared = Shared::default();
    let accounts = registry_on(
        &shared,
        &Groups::default(),
        "7/run-1",
        listing(&[AgentId::CLAUDE, AgentId::CODEX, AgentId::KIRO]),
    );
    for kind in [AccountKind::ApiKey, AccountKind::Default] {
        assert_eq!(
            accounts.add(add("p1", AgentId::CODEX, "Key", kind, "r1")),
            Err(AccountCommandError::KindNotOffered)
        );
    }
    assert_eq!(
        accounts.add(add("p1", AgentId::KIRO, "Work", AccountKind::Folder, "r2")),
        Err(AccountCommandError::KindNotOffered)
    );
    assert_eq!(
        accounts.add(add("p1", AgentId::CLAUDE, " ", AccountKind::Folder, "r3")),
        Err(AccountCommandError::InvalidLabel)
    );
    assert!(shared.world().folders.is_empty());
    assert!(shared.world().folder_at_insert.is_empty());
}

#[test]
fn the_start_sweep_deletes_folders_with_no_row_and_keeps_the_rest() {
    let shared = Shared::default();
    let accounts = registry(&shared);
    let kept = accounts
        .add(add(
            "p1",
            AgentId::CLAUDE,
            "Work",
            AccountKind::Folder,
            "r1",
        ))
        .expect("add");
    let orphan = AgentAccountId::parse("acct_zzzzzzzzzz").expect("id");
    shared.world().folders.insert((AgentId::CODEX, orphan));
    accounts.start().expect("start");
    let folders: Vec<_> = shared.world().folders.iter().cloned().collect();
    assert_eq!(folders, vec![(AgentId::CLAUDE, kept.id().clone())]);
}

#[test]
fn rename_needs_the_revision_the_person_saw() {
    let shared = Shared::default();
    let accounts = registry(&shared);
    let made = accounts
        .add(add(
            "p1",
            AgentId::CLAUDE,
            "Work",
            AccountKind::Folder,
            "r1",
        ))
        .expect("add");
    let renamed = accounts
        .rename(
            &caller("p1"),
            AgentId::CLAUDE,
            made.id(),
            "Job",
            made.revision(),
        )
        .expect("rename");
    assert_eq!(renamed.label().as_str(), "Job");
    assert_eq!(renamed.revision(), made.revision() + 1);
    assert_eq!(
        accounts.rename(
            &caller("p1"),
            AgentId::CLAUDE,
            made.id(),
            "Old",
            made.revision()
        ),
        Err(AccountCommandError::RevisionMoved(renamed.revision()))
    );
    assert_eq!(
        accounts.rename(
            &caller("p2"),
            AgentId::CLAUDE,
            made.id(),
            "Mine",
            renamed.revision()
        ),
        Err(AccountCommandError::NotFound)
    );
    let default = AgentAccountId::default_account();
    assert_eq!(
        accounts
            .rename(&admin("p2"), AgentId::CLAUDE, &default, "Shared", 0)
            .expect("default renames")
            .label()
            .as_str(),
        "Shared"
    );
}

#[test]
fn a_default_is_per_person_and_only_on_an_account_they_see() {
    let shared = Shared::default();
    let accounts = registry(&shared);
    let made = accounts
        .add(add("p1", AgentId::CODEX, "Work", AccountKind::Folder, "r1"))
        .expect("add");
    accounts
        .set_default(&caller("p1"), AgentId::CODEX, made.id())
        .expect("default");
    assert_eq!(
        accounts.set_default(&caller("p2"), AgentId::CODEX, made.id()),
        Err(AccountCommandError::NotFound)
    );
    let mine = accounts.list(&caller("p1")).expect("list");
    assert!(mine
        .iter()
        .any(|view| view.account.id() == made.id() && view.is_default));
    assert!(accounts
        .list(&caller("p2"))
        .expect("list")
        .iter()
        .all(|view| !view.is_default));
}

#[test]
fn the_policy_decides_who_manages_an_account() {
    let shared = Shared::default();
    let accounts = registry(&shared);
    let default = AgentAccountId::default_account();
    assert_eq!(
        accounts.rename(&caller("p1"), AgentId::CODEX, &default, "Mine", 0),
        Err(AccountCommandError::Forbidden)
    );
    accounts
        .set_default(&caller("p1"), AgentId::CODEX, &default)
        .expect("anyone chooses default");
    let inactive = AccountCaller {
        active: false,
        ..caller("p1")
    };
    assert!(accounts.list(&inactive).expect("list").is_empty());
    let mut refused = add("p1", AgentId::CODEX, "Work", AccountKind::Folder, "r1");
    refused.caller.active = false;
    assert_eq!(accounts.add(refused), Err(AccountCommandError::Forbidden));
    assert!(shared.world().folders.is_empty());
}

#[test]
fn the_start_sweep_keeps_a_removing_accounts_folder() {
    let shared = Shared::default();
    let accounts = registry(&shared);
    let made = accounts
        .add(add("p1", AgentId::CODEX, "Work", AccountKind::Folder, "r1"))
        .expect("add");
    let index = shared.world().rows.len() - 1;
    let removing = AgentAccount::restored(
        made.id().clone(),
        made.agent(),
        made.owner().cloned(),
        made.label().clone(),
        made.kind(),
        AccountState::Removing,
        made.revision() + 1,
    )
    .expect("row");
    shared.world().rows[index].0 = removing;
    accounts.start().expect("start");
    assert!(shared
        .world()
        .folders
        .contains(&(AgentId::CODEX, made.id().clone())));
}

fn mark_removing(shared: &Shared, made: &AgentAccount) {
    let mut world = shared.world();
    let row = world
        .rows
        .iter_mut()
        .find(|(row, _)| row.id() == made.id())
        .expect("row");
    row.0 = AgentAccount::restored(
        made.id().clone(),
        made.agent(),
        made.owner().cloned(),
        made.label().clone(),
        made.kind(),
        AccountState::Removing,
        made.revision() + 1,
    )
    .expect("row");
}

/// `AtomicLease`: an admitted process has its record and lease from the one
/// step, and gives both back when it ends.
#[test]
fn an_admitted_process_holds_a_record_and_a_lease_until_it_ends() {
    let shared = Shared::default();
    let groups = Groups::default();
    let accounts = Arc::new(registry_in_run(&shared, &groups, "7/run-1"));
    let default = AgentAccountId::default_account();
    let mut lease = accounts
        .admit(AgentId::CLAUDE, &default, OpeningPurpose::Turn)
        .expect("admitted");
    assert_eq!(accounts.leases_on(AgentId::CLAUDE, &default), 1);
    let recorded = shared
        .world()
        .processes
        .values()
        .cloned()
        .collect::<Vec<_>>();
    assert_eq!(
        recorded,
        vec![Recorded {
            agent: AgentId::CLAUDE,
            account: default.clone(),
            purpose: "turn",
            run: "7/run-1".to_owned(),
            spawned: None,
        }]
    );
    groups.world().leaders.insert(4242, 77);
    lease.spawned(4242).expect("recorded");
    assert_eq!(
        shared
            .world()
            .processes
            .values()
            .next()
            .expect("record")
            .spawned,
        Some((4242, 77))
    );
    drop(lease);
    assert_eq!(accounts.leases_on(AgentId::CLAUDE, &default), 0);
    assert!(shared.world().processes.is_empty());
}

/// `OneAdmission`: every purpose asks the same rule. A removing account
/// admits only its removal's logout, once no other lease holds it; a gone
/// one admits nothing.
#[test]
fn a_removing_account_admits_only_its_logout_and_a_gone_one_nothing() {
    let shared = Shared::default();
    let accounts = Arc::new(registry_in_run(&shared, &Groups::default(), "7/run-1"));
    let made = accounts
        .add(add("p1", AgentId::CODEX, "Work", AccountKind::Folder, "r1"))
        .expect("add");
    let eraser = accounts
        .admit(AgentId::CODEX, made.id(), OpeningPurpose::Delete)
        .expect("an active account admits the eraser");
    assert!(accounts
        .admit(AgentId::CODEX, made.id(), OpeningPurpose::Logout)
        .is_err());
    mark_removing(&shared, &made);
    for purpose in [
        OpeningPurpose::Turn,
        OpeningPurpose::Delete,
        OpeningPurpose::StatusProbe,
    ] {
        assert_eq!(
            accounts
                .admit(AgentId::CODEX, made.id(), purpose)
                .err()
                .map(|refusal| refusal.code),
            Some(ACCOUNT_UNAVAILABLE)
        );
    }
    assert!(
        accounts
            .admit(AgentId::CODEX, made.id(), OpeningPurpose::Logout)
            .is_err(),
        "the logout waits for the eraser's lease"
    );
    drop(eraser);
    let logout = accounts
        .admit(AgentId::CODEX, made.id(), OpeningPurpose::Logout)
        .expect("the removal's logout");
    assert_eq!(accounts.leases_on(AgentId::CODEX, made.id()), 1);
    drop(logout);
    let gone = AgentAccountId::parse("acct_zzzzzzzzzz").expect("id");
    assert_eq!(
        accounts
            .admit(AgentId::CODEX, &gone, OpeningPurpose::Turn)
            .err()
            .map(|refusal| refusal.code),
        Some(ACCOUNT_UNAVAILABLE)
    );
    assert!(shared.world().processes.is_empty());
}

/// `StartProcessSweep`: the start ends each group an older run recorded that
/// still runs (its leader, or members whose leader exited), leaves a reused
/// id alone, and deletes every older record; this run's records stay.
#[test]
fn the_start_ends_older_runs_groups_that_still_run_and_deletes_their_records() {
    let shared = Shared::default();
    let groups = Groups::default();
    let before = Arc::new(registry_in_run(&shared, &groups, "7/run-1"));
    let default = AgentAccountId::default_account();
    let mut leases = Vec::new();
    for (group, started) in [(101, 1), (102, 2), (103, 3), (104, 4)] {
        let mut lease = before
            .admit(AgentId::CLAUDE, &default, OpeningPurpose::Turn)
            .expect("admitted");
        groups.world().leaders.insert(group, started);
        lease.spawned(group).expect("recorded");
        leases.push(lease);
    }
    let unspawned = before
        .admit(AgentId::CLAUDE, &default, OpeningPurpose::Turn)
        .expect("admitted");
    {
        let mut world = groups.world();
        world.leaders.insert(102, 99);
        world.leaders.remove(&103);
        world.orphaned.insert(103);
        world.leaders.remove(&104);
    }
    std::mem::forget(leases);
    std::mem::forget(unspawned);
    let after = Arc::new(registry_in_run(&shared, &groups, "7/run-2"));
    let mine = after
        .admit(AgentId::CLAUDE, &default, OpeningPurpose::Turn)
        .expect("admitted");
    let mut ended = groups.world().ended.clone();
    ended.sort_unstable();
    assert_eq!(ended, vec![101, 103], "still running, by leader or members");
    assert!(
        groups.world().leaders.contains_key(&102),
        "a reused id is left alone"
    );
    let left: Vec<String> = shared
        .world()
        .processes
        .values()
        .map(|record| record.run.clone())
        .collect();
    assert_eq!(left, vec!["7/run-2".to_owned()]);
    drop(mine);
}

/// The gate maps a launch's account to the registry's row.
#[test]
fn the_gate_admits_a_launch_on_its_account() {
    use nessa_types::agents::launch::{AccountRef, LaunchIdentity, OpeningGate};
    let shared = Shared::default();
    let accounts = Arc::new(registry_in_run(&shared, &Groups::default(), "7/run-1"));
    let made = accounts
        .add(add("p1", AgentId::CODEX, "Work", AccountKind::Folder, "r1"))
        .expect("add");
    let gate = AccountGate(accounts.clone());
    let lease = gate
        .admit(
            &LaunchIdentity {
                agent: AgentId::CODEX,
                account: AccountRef::Registered(made.id().clone()),
                model: None,
            },
            OpeningPurpose::Turn,
        )
        .expect("admitted");
    assert_eq!(accounts.leases_on(AgentId::CODEX, made.id()), 1);
    drop(lease);
    assert!(gate
        .admit(
            &LaunchIdentity::default_of(AgentId::CLAUDE),
            OpeningPurpose::Turn
        )
        .is_ok());
}

/// A record from an earlier boot, or a run whose boot was unknown, names no
/// process that can still run: the start deletes it and ends nothing, even
/// when a group of that id runs now.
#[test]
fn the_start_ends_nothing_an_earlier_boot_recorded() {
    let shared = Shared::default();
    let groups = Groups::default();
    let default = AgentAccountId::default_account();
    for run in ["6/run-0", "unknown/run-0"] {
        let before = Arc::new(registry_in_run(&shared, &groups, run));
        let mut lease = before
            .admit(AgentId::CLAUDE, &default, OpeningPurpose::Turn)
            .expect("admitted");
        groups.world().leaders.insert(301, 5);
        lease.spawned(301).expect("recorded");
        std::mem::forget(lease);
    }
    let _after = registry_in_run(&shared, &groups, "7/run-1");
    assert!(groups.world().ended.is_empty());
    assert!(shared.world().processes.is_empty());
}

#[test]
fn a_retry_is_checked_against_what_its_first_attempt_asked_even_after_a_rename() {
    let shared = Shared::default();
    let accounts = registry(&shared);
    let asked = add("p1", AgentId::CODEX, "Work", AccountKind::Folder, "r1");
    let made = accounts.add(asked.clone()).expect("add");
    let renamed = accounts
        .rename(
            &caller("p1"),
            AgentId::CODEX,
            made.id(),
            "Job",
            made.revision(),
        )
        .expect("rename");
    assert_eq!(accounts.add(asked), Ok(renamed));
    assert_eq!(
        accounts.add(add("p1", AgentId::CODEX, "Job", AccountKind::Folder, "r1")),
        Err(AccountCommandError::RequestReused)
    );
}

#[test]
fn each_change_records_who_asked_and_what_it_was_before() {
    let shared = Shared::default();
    let accounts = registry(&shared);
    let made = accounts
        .add(add("p1", AgentId::CODEX, "Work", AccountKind::Folder, "r1"))
        .expect("add");
    accounts
        .set_default(&caller("p1"), AgentId::CODEX, made.id())
        .expect("default");
    let default = AgentAccountId::default_account();
    accounts
        .set_default(&caller("p1"), AgentId::CODEX, &default)
        .expect("back to default");
    accounts
        .rename(&admin("p2"), AgentId::CODEX, &default, "Shared", 0)
        .expect("admin renames the default");
    let changes = shared.world().changes.clone();
    let by = |evidence: &AccountEvidence| {
        (
            evidence.by.principal.as_str().to_owned(),
            evidence.by.role.clone(),
            evidence.by.surface.clone(),
        )
    };
    assert_eq!(changes.len(), 4);
    assert_eq!(
        by(&changes[0]),
        ("p1".into(), "member".into(), "cred_p1".into())
    );
    assert_eq!(
        changes[0].change,
        AccountChange::Added {
            label: AccountLabel::parse("Work").unwrap(),
            kind: AccountKind::Folder,
            request_id: "r1".to_owned(),
        }
    );
    assert_eq!(
        changes[1].change,
        AccountChange::DefaultChosen { before: None }
    );
    assert_eq!(
        changes[2].change,
        AccountChange::DefaultChosen {
            before: Some(made.id().clone())
        }
    );
    assert_eq!(
        by(&changes[3]),
        ("p2".into(), "admin".into(), "cred_p2".into())
    );
    assert_eq!(changes[3].account, default);
    assert_eq!(
        changes[3].change,
        AccountChange::Renamed {
            before: AccountLabel::parse(DEFAULT_LABEL).unwrap(),
            after: AccountLabel::parse("Shared").unwrap(),
            revision: 1,
        }
    );
}

#[test]
fn a_change_whose_record_cannot_be_written_is_not_made() {
    let shared = Shared::default();
    let accounts = registry(&shared);
    let made = accounts
        .add(add("p1", AgentId::CODEX, "Work", AccountKind::Folder, "r1"))
        .expect("add");
    shared.world().fail_record = true;
    assert_eq!(
        accounts.add(add("p1", AgentId::CODEX, "Home", AccountKind::Folder, "r2")),
        Err(AccountCommandError::Unavailable)
    );
    assert_eq!(
        accounts.rename(
            &caller("p1"),
            AgentId::CODEX,
            made.id(),
            "Job",
            made.revision()
        ),
        Err(AccountCommandError::Unavailable)
    );
    assert_eq!(
        accounts.set_default(&caller("p1"), AgentId::CODEX, made.id()),
        Err(AccountCommandError::Unavailable)
    );
    let world = shared.world();
    assert_eq!(world.changes.len(), 1);
    assert_eq!(world.folders.len(), 1, "the refused add deleted its folder");
    drop(world);
    let mine = accounts.list(&caller("p1")).expect("list");
    let work = mine
        .iter()
        .find(|view| view.account.id() == made.id())
        .expect("work");
    assert_eq!(work.account.label().as_str(), "Work");
    assert!(!work.is_default);
    assert!(!mine
        .iter()
        .any(|view| view.account.label().as_str() == "Home"));
}

#[test]
fn a_group_not_confirmed_gone_keeps_its_record_and_holds_only_its_account() {
    let shared = Shared::default();
    let groups = Groups::default();
    let before = Arc::new(registry_in_run(&shared, &groups, "7/run-1"));
    let made = before
        .add(add("p1", AgentId::CODEX, "Work", AccountKind::Folder, "r1"))
        .expect("add");
    let mut lease = before
        .admit(AgentId::CODEX, made.id(), OpeningPurpose::Turn)
        .expect("admitted");
    {
        let mut world = groups.world();
        world.leaders.insert(201, 5);
        world.stuck.insert(201);
    }
    lease.spawned(201).expect("recorded");
    std::mem::forget(lease);
    let after = Arc::new(registry_in_run(&shared, &groups, "7/run-2"));
    assert_eq!(groups.world().ended, vec![201]);
    assert_eq!(
        after
            .admit(AgentId::CODEX, made.id(), OpeningPurpose::Turn)
            .err()
            .map(|refusal| refusal.code),
        Some(ACCOUNT_UNAVAILABLE),
        "its account admits nothing while the old group may run"
    );
    let default = AgentAccountId::default_account();
    drop(
        after
            .admit(AgentId::CODEX, &default, OpeningPurpose::Turn)
            .expect("another account is served"),
    );
    let runs = |shared: &Shared| -> Vec<String> {
        shared
            .world()
            .processes
            .values()
            .map(|record| record.run.clone())
            .collect()
    };
    assert_eq!(
        runs(&shared),
        vec!["7/run-1".to_owned()],
        "the record is kept"
    );
    {
        let mut world = groups.world();
        world.stuck.remove(&201);
        world.leaders.remove(&201);
    }
    let mine = after
        .admit(AgentId::CODEX, made.id(), OpeningPurpose::Turn)
        .expect("admitted once the old group is gone");
    assert_eq!(
        runs(&shared),
        vec!["7/run-2".to_owned()],
        "the old record went"
    );
    drop(mine);
}

#[test]
fn a_lease_dropped_while_its_group_runs_keeps_the_record_until_the_group_is_gone() {
    let shared = Shared::default();
    let groups = Groups::default();
    let registry = Arc::new(registry_in_run(&shared, &groups, "7/run-1"));
    let made = registry
        .add(add("p1", AgentId::CODEX, "Work", AccountKind::Folder, "r1"))
        .expect("add");
    let mut ended = registry
        .admit(AgentId::CODEX, made.id(), OpeningPurpose::Turn)
        .expect("admitted");
    groups.world().leaders.insert(300, 5);
    ended.spawned(300).expect("recorded");
    drop(ended);
    assert_eq!(groups.world().ended, vec![300], "a running group is ended");
    assert!(
        shared.world().processes.is_empty(),
        "a group confirmed gone loses its record"
    );
    let mut stuck = registry
        .admit(AgentId::CODEX, made.id(), OpeningPurpose::Turn)
        .expect("admitted");
    {
        let mut world = groups.world();
        world.leaders.insert(301, 6);
        world.stuck.insert(301);
    }
    stuck.spawned(301).expect("recorded");
    drop(stuck);
    assert_eq!(shared.world().processes.len(), 1, "the record stays");
    assert_eq!(
        registry
            .admit(AgentId::CODEX, made.id(), OpeningPurpose::Turn)
            .err()
            .map(|refusal| refusal.code),
        Some(ACCOUNT_UNAVAILABLE),
        "its account admits nothing while the group may run"
    );
    {
        let mut world = groups.world();
        world.stuck.remove(&301);
        world.leaders.remove(&301);
    }
    drop(
        registry
            .admit(AgentId::CODEX, made.id(), OpeningPurpose::Turn)
            .expect("admitted once the group is gone"),
    );
    assert!(shared.world().processes.is_empty(), "the kept record went");
}

#[test]
fn an_admission_while_a_dropped_lease_ends_its_group_is_refused() {
    let shared = Shared::default();
    let groups = Groups::default();
    let registry = Arc::new(registry_in_run(&shared, &groups, "7/run-1"));
    let made = registry
        .add(add("p1", AgentId::CODEX, "Work", AccountKind::Folder, "r1"))
        .expect("add");
    let mut lease = registry
        .admit(AgentId::CODEX, made.id(), OpeningPurpose::Turn)
        .expect("admitted");
    {
        let mut world = groups.world();
        world.leaders.insert(302, 7);
        world.stuck.insert(302);
    }
    lease.spawned(302).expect("recorded");
    let during = Arc::new(Mutex::new(None));
    {
        let registry = registry.clone();
        let id = made.id().clone();
        let during = during.clone();
        groups.world().while_ending = Some(Box::new(move || {
            let refusal = registry
                .admit(AgentId::CODEX, &id, OpeningPurpose::Turn)
                .err()
                .map(|refusal| refusal.code);
            *during.lock().expect("during") = Some(refusal);
        }));
    }
    drop(lease);
    assert_eq!(
        *during.lock().expect("during"),
        Some(Some(ACCOUNT_UNAVAILABLE)),
        "no opening is admitted while the group is being ended"
    );
    assert_eq!(shared.world().processes.len(), 1, "the record stays");
}

#[test]
fn every_added_account_runs_in_its_own_folder_and_default_in_the_agents_own_home() {
    let shared = Shared::default();
    let accounts = registry(&shared);
    let folder = accounts
        .add(add("p1", AgentId::CODEX, "Work", AccountKind::Folder, "r1"))
        .expect("add");
    let keyed = accounts
        .add(add("p1", AgentId::CLAUDE, "Key", AccountKind::ApiKey, "r2"))
        .expect("add");
    assert!(shared
        .world()
        .folders
        .contains(&(AgentId::CLAUDE, keyed.id().clone())));
    for made in [&folder, &keyed] {
        let launch = accounts.launch(made.agent(), made.id()).expect("launch");
        assert_eq!(launch.kind, made.kind());
        assert_eq!(
            launch.home,
            Some(
                std::path::Path::new("/accounts")
                    .join(made.agent().name())
                    .join(made.id().as_str())
            )
        );
    }
    let default = accounts
        .launch(AgentId::CODEX, &AgentAccountId::default_account())
        .expect("default");
    assert_eq!((default.kind, default.home), (AccountKind::Default, None));
    assert_eq!(
        accounts.launch(AgentId::CLAUDE, folder.id()).err(),
        Some(AccountCommandError::NotFound),
        "an account is launched only for its own agent"
    );
}

fn set_key<'a>(
    caller: &'a AccountCaller,
    agent: AgentId,
    id: &'a AgentAccountId,
    key: &'a str,
    expected_revision: u64,
    request_id: &'a str,
) -> SetKey<'a> {
    SetKey {
        caller,
        agent,
        id,
        key,
        expected_revision,
        request_id,
    }
}

fn key_in(shared: &Shared, made: &AgentAccount) -> Option<Vec<u8>> {
    shared
        .world()
        .keys
        .get(&(made.agent(), made.id().clone()))
        .cloned()
}

/// `SecretFirst` and `KeyIsLastAnswer`: an answered key change is the key a
/// launch on the account reads, and the row says a key is set.
#[test]
fn a_set_key_is_the_key_every_later_start_on_the_account_reads() {
    let shared = Shared::default();
    let accounts = registry(&shared);
    let me = caller("p1");
    let made = accounts
        .add(add(
            "p1",
            AgentId::CLAUDE,
            "Work key",
            AccountKind::ApiKey,
            "r1",
        ))
        .expect("add");
    assert!(!made.key_set());
    let launch = accounts.launch(AgentId::CLAUDE, made.id()).expect("launch");
    let key = launch.key.expect("an apiKey launch reads its key");
    assert!(matches!(key.read(AgentId::CLAUDE), Ok(None)), "no key yet");

    let keyed = accounts
        .set_key(set_key(
            &me,
            AgentId::CLAUDE,
            made.id(),
            "sk-one",
            made.revision(),
            "k1",
        ))
        .expect("set");
    assert!(keyed.key_set());
    assert_eq!(keyed.revision(), made.revision() + 1);
    assert_eq!(key_in(&shared, &made).as_deref(), Some(&b"sk-one"[..]));
    let Ok(Some(read)) = key.read(AgentId::CLAUDE) else {
        panic!("a key")
    };
    assert_eq!(read.kind(), AgentCredentialKind::ApiKey);
    assert_eq!(read.expose(), "sk-one");
    assert!(
        matches!(key.read(AgentId::CODEX), Ok(None)),
        "another agent reads nothing"
    );

    accounts
        .set_key(set_key(
            &me,
            AgentId::CLAUDE,
            made.id(),
            "sk-two",
            keyed.revision(),
            "k2",
        ))
        .expect("set again");
    let Ok(Some(read)) = key.read(AgentId::CLAUDE) else {
        panic!("a key")
    };
    assert_eq!(
        read.expose(),
        "sk-two",
        "the next start reads the key set last"
    );
    let recorded: Vec<_> = shared
        .world()
        .changes
        .iter()
        .filter_map(|evidence| match &evidence.change {
            AccountChange::KeySet {
                request_id,
                fingerprint,
                ..
            } => {
                assert!(!fingerprint.contains("sk-"), "a record never holds the key");
                Some(request_id.clone())
            }
            _ => None,
        })
        .collect();
    assert_eq!(recorded, ["k1", "k2"]);
}

#[test]
fn a_key_retry_answers_its_first_result_and_another_key_under_its_id_is_refused() {
    let shared = Shared::default();
    let accounts = registry(&shared);
    let me = caller("p1");
    let made = accounts
        .add(add(
            "p1",
            AgentId::CLAUDE,
            "Work key",
            AccountKind::ApiKey,
            "r1",
        ))
        .expect("add");
    let first = accounts
        .set_key(set_key(
            &me,
            AgentId::CLAUDE,
            made.id(),
            "sk-one",
            made.revision(),
            "k1",
        ))
        .expect("set");
    let writes = shared.world().key_writes.len();
    assert_eq!(
        accounts.set_key(set_key(
            &me,
            AgentId::CLAUDE,
            made.id(),
            "sk-one",
            made.revision(),
            "k1"
        )),
        Ok(first)
    );
    assert_eq!(
        accounts.set_key(set_key(
            &me,
            AgentId::CLAUDE,
            made.id(),
            "sk-other",
            made.revision(),
            "k1"
        )),
        Err(AccountCommandError::RequestReused)
    );
    assert_eq!(
        shared.world().key_writes.len(),
        writes,
        "a retry writes nothing"
    );
    assert_eq!(key_in(&shared, &made).as_deref(), Some(&b"sk-one"[..]));
}

#[test]
fn a_key_change_is_refused_before_anything_is_written_unless_it_may_run() {
    let shared = Shared::default();
    let accounts = registry(&shared);
    let me = caller("p1");
    let keyed = accounts
        .add(add(
            "p1",
            AgentId::CLAUDE,
            "Work key",
            AccountKind::ApiKey,
            "r1",
        ))
        .expect("add");
    let folder = accounts
        .add(add(
            "p1",
            AgentId::CLAUDE,
            "Work",
            AccountKind::Folder,
            "r2",
        ))
        .expect("add");
    let default = AgentAccountId::default_account();
    let cases = [
        (
            set_key(&me, AgentId::CLAUDE, keyed.id(), "", keyed.revision(), "a"),
            AccountCommandError::InvalidKey,
        ),
        (
            set_key(
                &me,
                AgentId::CLAUDE,
                keyed.id(),
                "sk one",
                keyed.revision(),
                "b",
            ),
            AccountCommandError::InvalidKey,
        ),
        (
            set_key(
                &me,
                AgentId::CLAUDE,
                keyed.id(),
                "sk-one",
                keyed.revision() + 1,
                "c",
            ),
            AccountCommandError::RevisionMoved(keyed.revision()),
        ),
        (
            set_key(
                &me,
                AgentId::CLAUDE,
                folder.id(),
                "sk-one",
                folder.revision(),
                "d",
            ),
            AccountCommandError::KindNotOffered,
        ),
        (
            set_key(&me, AgentId::CLAUDE, &default, "sk-one", 0, "e"),
            AccountCommandError::Forbidden,
        ),
        (
            set_key(
                &me,
                AgentId::CODEX,
                keyed.id(),
                "sk-one",
                keyed.revision(),
                "f",
            ),
            AccountCommandError::NotFound,
        ),
    ];
    for (asked, refused) in cases {
        assert_eq!(accounts.set_key(asked), Err(refused));
    }
    let other = caller("p2");
    assert_eq!(
        accounts.set_key(set_key(
            &other,
            AgentId::CLAUDE,
            keyed.id(),
            "sk-one",
            keyed.revision(),
            "g"
        )),
        Err(AccountCommandError::NotFound),
        "only the owner's own rows are found"
    );
    let long = "k".repeat(MAX_KEY_BYTES + 1);
    assert_eq!(
        accounts.set_key(set_key(
            &me,
            AgentId::CLAUDE,
            keyed.id(),
            &long,
            keyed.revision(),
            "h"
        )),
        Err(AccountCommandError::InvalidKey)
    );
    assert!(shared.world().key_writes.is_empty());
}

#[test]
fn a_key_that_moved_on_is_put_back_and_unknown_when_it_cannot_be() {
    for (stuck, answer) in [
        (false, AccountCommandError::RevisionMoved(2)),
        (true, AccountCommandError::Unavailable),
    ] {
        let shared = Shared::default();
        let accounts = registry(&shared);
        let kind = AccountKind::ApiKey;
        let made = accounts.add(add("p1", AgentId::CLAUDE, "Work key", kind, "r1"));
        let made = made.expect("add");
        shared.world().renamed_during_a_key_write = true;
        shared.world().fail_key_delete = stuck;
        let me = caller("p1");
        let revision = made.revision();
        let asked = set_key(&me, AgentId::CLAUDE, made.id(), "sk-one", revision, "k1");
        assert_eq!(accounts.set_key(asked), Err(answer));
        assert_eq!(key_in(&shared, &made).is_some(), stuck);
    }
}

/// `ActiveOnly`: once a removal marked the account, no key is written for it.
#[test]
fn an_account_being_removed_takes_no_key() {
    let shared = Shared::default();
    let accounts = registry(&shared);
    let made = accounts
        .add(add(
            "p1",
            AgentId::CLAUDE,
            "Work key",
            AccountKind::ApiKey,
            "r1",
        ))
        .expect("add");
    mark_removing(&shared, &made);
    assert_eq!(
        accounts.set_key(set_key(
            &caller("p1"),
            AgentId::CLAUDE,
            made.id(),
            "sk-one",
            made.revision() + 1,
            "k1"
        )),
        Err(AccountCommandError::NotActive)
    );
    assert!(shared.world().key_writes.is_empty());
}

/// `Restore`: a change whose record is not written puts back the key it
/// found, so the vault holds the last answered key.
#[test]
fn a_key_change_whose_record_is_not_written_puts_back_the_key_it_found() {
    let shared = Shared::default();
    let accounts = registry(&shared);
    let me = caller("p1");
    let made = accounts
        .add(add(
            "p1",
            AgentId::CLAUDE,
            "Work key",
            AccountKind::ApiKey,
            "r1",
        ))
        .expect("add");
    shared.world().fail_record = true;
    assert_eq!(
        accounts.set_key(set_key(
            &me,
            AgentId::CLAUDE,
            made.id(),
            "sk-one",
            made.revision(),
            "k1"
        )),
        Err(AccountCommandError::Unavailable)
    );
    assert_eq!(
        key_in(&shared, &made),
        None,
        "no key was there, so none is left"
    );
    shared.world().fail_record = false;
    let keyed = accounts
        .set_key(set_key(
            &me,
            AgentId::CLAUDE,
            made.id(),
            "sk-one",
            made.revision(),
            "k2",
        ))
        .expect("set");
    shared.world().fail_record = true;
    assert_eq!(
        accounts.set_key(set_key(
            &me,
            AgentId::CLAUDE,
            made.id(),
            "sk-two",
            keyed.revision(),
            "k3"
        )),
        Err(AccountCommandError::Unavailable)
    );
    assert_eq!(key_in(&shared, &made).as_deref(), Some(&b"sk-one"[..]));
    let row = accounts.launch(AgentId::CLAUDE, made.id()).expect("launch");
    assert_eq!(row.kind, AccountKind::ApiKey);
    shared.world().fail_record = false;
    shared.world().fail_key_write = true;
    assert_eq!(
        accounts.set_key(set_key(
            &me,
            AgentId::CLAUDE,
            made.id(),
            "sk-two",
            keyed.revision(),
            "k4"
        )),
        Err(AccountCommandError::Unavailable),
        "a key that cannot be written records nothing"
    );
    assert_eq!(key_in(&shared, &made).as_deref(), Some(&b"sk-one"[..]));
}

struct Programs(
    Result<Option<std::path::PathBuf>, ProgramUnknown>,
    Option<(AgentId, Option<std::path::PathBuf>, SignInProvider)>,
);

impl AgentPrograms for Programs {
    fn program(&self, _: AgentId) -> Result<Option<std::path::PathBuf>, ProgramUnknown> {
        self.0.clone()
    }

    fn account_sign_in(&self, account: &AccountLaunch) -> AccountSignIn {
        let provider = match &self.1 {
            Some((on, at, provider)) if *on == account.agent && *at == account.home => *provider,
            _ => SignInProvider::Own,
        };
        AccountSignIn {
            provider,
            home: account.home.clone(),
        }
    }
}

fn with_program(shared: &Shared, program: Result<Option<&str>, ProgramUnknown>) -> AgentAccounts {
    registry(shared).with_programs(Arc::new(Programs(
        program.map(|found| found.map(std::path::PathBuf::from)),
        None,
    )))
}

#[test]
fn spec_aacct_001_folder_sign_in_command() {
    let shared = Shared::default();
    let accounts = with_program(&shared, Ok(Some("/nessa/agents/codex/bin/codex")));
    let made = accounts
        .add(add("p1", AgentId::CODEX, "Work", AccountKind::Folder, "r1"))
        .expect("add");
    let command = accounts
        .sign_in_command(&caller("p1"), AgentId::CODEX, made.id())
        .expect("command");
    let launch = accounts.launch(AgentId::CODEX, made.id()).expect("launch");
    assert_eq!(
        command,
        SignInCommand {
            program: "/nessa/agents/codex/bin/codex".into(),
            args: vec!["login".to_owned()],
            environment: vec![(
                "CODEX_HOME".to_owned(),
                launch.home.expect("a folder account has a home")
            )],
        }
    );
    let claude = accounts
        .add(add(
            "p1",
            AgentId::CLAUDE,
            "Work",
            AccountKind::Folder,
            "r2",
        ))
        .expect("add");
    let command = accounts
        .sign_in_command(&caller("p1"), AgentId::CLAUDE, claude.id())
        .expect("command");
    assert_eq!(command.args, vec!["auth".to_owned(), "login".to_owned()]);
    assert_eq!(command.environment[0].0, "CLAUDE_CONFIG_DIR");
}

struct HomelessAnswer;

impl AgentPrograms for HomelessAnswer {
    fn program(&self, _: AgentId) -> Result<Option<std::path::PathBuf>, ProgramUnknown> {
        Ok(Some("/bin/codex".into()))
    }

    fn account_sign_in(&self, _: &AccountLaunch) -> AccountSignIn {
        AccountSignIn {
            provider: SignInProvider::Own,
            home: None,
        }
    }
}

#[test]
fn spec_hostrt_010_a_folder_account_signs_in_at_the_folder_the_gateway_keeps() {
    let shared = Shared::default();
    let accounts = registry(&shared).with_programs(Arc::new(HomelessAnswer));
    let made = accounts
        .add(add("p1", AgentId::CODEX, "Work", AccountKind::Folder, "r1"))
        .expect("add");
    let home = accounts
        .launch(AgentId::CODEX, made.id())
        .expect("launch")
        .home
        .expect("a folder account has a home");
    assert_eq!(
        accounts
            .sign_in_command(&caller("p1"), AgentId::CODEX, made.id())
            .expect("command")
            .environment,
        vec![("CODEX_HOME".to_owned(), home)]
    );
}

#[test]
fn only_the_owners_active_folder_account_is_signed_in_and_only_with_an_installed_program() {
    let shared = Shared::default();
    let accounts = with_program(&shared, Ok(Some("/bin/codex")));
    let folder = accounts
        .add(add("p1", AgentId::CODEX, "Work", AccountKind::Folder, "r1"))
        .expect("add");
    let keyed = accounts
        .add(add("p1", AgentId::CLAUDE, "Key", AccountKind::ApiKey, "r2"))
        .expect("add");
    let refused = |accounts: &AgentAccounts, who: &str, agent, id: &AgentAccountId| {
        accounts.sign_in_command(&caller(who), agent, id).err()
    };
    assert_eq!(
        refused(
            &accounts,
            "p1",
            AgentId::CODEX,
            &AgentAccountId::default_account()
        ),
        Some(AccountCommandError::Forbidden),
        "default signs in with the agent's own sign-in, never through an account"
    );
    assert_eq!(
        refused(&accounts, "p2", AgentId::CODEX, folder.id()),
        Some(AccountCommandError::NotFound),
        "another person's account is not theirs to see"
    );
    assert_eq!(
        refused(&accounts, "p1", AgentId::CLAUDE, keyed.id()),
        Some(AccountCommandError::KindNotOffered)
    );
    assert_eq!(
        refused(&accounts, "p1", AgentId::CLAUDE, folder.id()),
        Some(AccountCommandError::NotFound),
        "an account signs in only for its own agent"
    );
    let missing = with_program(&shared, Ok(None));
    assert_eq!(
        refused(&missing, "p1", AgentId::CODEX, folder.id()),
        Some(AccountCommandError::NotInstalled)
    );
    let unknown = with_program(&shared, Err(ProgramUnknown));
    assert_eq!(
        refused(&unknown, "p1", AgentId::CODEX, folder.id()),
        Some(AccountCommandError::Unavailable)
    );
    mark_removing(&shared, &folder);
    assert_eq!(
        refused(&accounts, "p1", AgentId::CODEX, folder.id()),
        Some(AccountCommandError::NotActive)
    );
}

#[test]
fn spec_hostrt_010_an_admin_signs_the_shared_default_in_with_the_resolved_program() {
    let shared = Shared::default();
    let accounts = with_program(&shared, Ok(Some("/opt/my tools/codex")));
    let default = AgentAccountId::default_account();
    assert_eq!(
        accounts.sign_in_command(&admin("p1"), AgentId::CODEX, &default),
        Ok(SignInCommand {
            program: "/opt/my tools/codex".into(),
            args: vec!["login".to_owned()],
            environment: Vec::new(),
        })
    );
    assert_eq!(
        accounts
            .sign_in_command(&caller("p1"), AgentId::CODEX, &default)
            .err(),
        Some(AccountCommandError::Forbidden)
    );
}

#[test]
fn spec_hostrt_010_an_account_on_a_third_party_provider_is_not_offered_a_sign_in() {
    let shared = Shared::default();
    let plain = with_program(&shared, Ok(Some("/bin/claude")));
    let folder = plain
        .add(add(
            "p1",
            AgentId::CLAUDE,
            "Work",
            AccountKind::Folder,
            "r1",
        ))
        .expect("add");
    let home = plain
        .launch(AgentId::CLAUDE, folder.id())
        .expect("launch")
        .home;
    let default = AgentAccountId::default_account();
    let on_default = registry(&shared).with_programs(Arc::new(Programs(
        Ok(Some("/bin/claude".into())),
        Some((AgentId::CLAUDE, None, SignInProvider::ThirdParty)),
    )));
    assert_eq!(
        on_default
            .sign_in_command(&admin("p1"), AgentId::CLAUDE, &default)
            .err(),
        Some(AccountCommandError::SignsInWithItsProvider)
    );
    assert!(on_default
        .sign_in_command(&caller("p1"), AgentId::CLAUDE, folder.id())
        .is_ok());
    let on_folder = registry(&shared).with_programs(Arc::new(Programs(
        Ok(Some("/bin/claude".into())),
        Some((AgentId::CLAUDE, home.clone(), SignInProvider::ThirdParty)),
    )));
    assert_eq!(
        on_folder
            .sign_in_command(&caller("p1"), AgentId::CLAUDE, folder.id())
            .err(),
        Some(AccountCommandError::SignsInWithItsProvider)
    );
    assert!(on_folder
        .sign_in_command(&admin("p1"), AgentId::CLAUDE, &default)
        .is_ok());
    let unknown = registry(&shared).with_programs(Arc::new(Programs(
        Ok(Some("/bin/claude".into())),
        Some((AgentId::CLAUDE, None, SignInProvider::Unknown)),
    )));
    assert_eq!(
        unknown
            .sign_in_command(&admin("p1"), AgentId::CLAUDE, &default)
            .err(),
        Some(AccountCommandError::ProviderUnanswered),
        "an agent that cannot say which provider it runs on is not signed in"
    );
    let missing = registry(&shared).with_programs(Arc::new(Programs(
        Ok(None),
        Some((AgentId::CLAUDE, None, SignInProvider::Unknown)),
    )));
    assert_eq!(
        missing
            .sign_in_command(&admin("p1"), AgentId::CLAUDE, &default)
            .err(),
        Some(AccountCommandError::NotInstalled)
    );
}

/// `ReadLocked`: a launch's read of the key waits for a key change in
/// flight, so it never runs on a key the change then puts back.
#[test]
fn a_launch_reads_the_key_only_between_key_changes() {
    let shared = Shared::default();
    let accounts = registry(&shared);
    let made = accounts
        .add(add("p1", AgentId::CLAUDE, "Key", AccountKind::ApiKey, "r1"))
        .expect("add");
    accounts
        .set_key(set_key(
            &caller("p1"),
            AgentId::CLAUDE,
            made.id(),
            "sk-one",
            made.revision(),
            "k1",
        ))
        .expect("keyed");
    let key = accounts
        .launch(AgentId::CLAUDE, made.id())
        .expect("launch")
        .key
        .expect("key");
    let in_flight = accounts.changing.lock().expect("change lock");
    let (sent, read) = std::sync::mpsc::channel();
    let reader = std::thread::spawn(move || {
        let credential = key.read(AgentId::CLAUDE);
        sent.send(matches!(credential, Ok(Some(_)))).expect("send");
    });
    nessa_timer::clock::os::sleep(std::time::Duration::from_millis(100));
    assert!(
        read.try_recv().is_err(),
        "the read waits while a key change holds the lock"
    );
    drop(in_flight);
    assert_eq!(read.recv(), Ok(true));
    reader.join().expect("joined");
}

#[derive(Clone, Default)]
struct SignOuts(Arc<Mutex<SignOutWorld>>);

#[derive(Default)]
struct SignOutWorld {
    ran: Vec<SignOutCommand>,
    fail: bool,
    /// The process group the sign-out names on its lease, if any.
    group: Option<u32>,
}

impl AccountSignOut for SignOuts {
    fn sign_out(
        &self,
        command: &SignOutCommand,
        lease: &mut dyn OpeningLease,
    ) -> Result<(), SignOutFailed> {
        let mut world = self.0.lock().expect("sign-outs");
        world.ran.push(command.clone());
        if let Some(group) = world.group {
            lease.spawned(group).map_err(|_| SignOutFailed)?;
        }
        if world.fail {
            Err(SignOutFailed)
        } else {
            Ok(())
        }
    }
}

struct Suspended(Arc<Mutex<Vec<(AgentId, AgentAccountId)>>>);

impl IdleHarnesses for Suspended {
    fn suspend_idle(&self, agent: AgentId, id: &AgentAccountId) {
        self.0.lock().expect("suspended").push((agent, id.clone()));
    }
}

fn removing_registry(
    shared: &Shared,
    sign_outs: &SignOuts,
    suspended: &Arc<Mutex<Vec<(AgentId, AgentAccountId)>>>,
) -> Arc<AgentAccounts> {
    Arc::new(
        with_program(shared, Ok(Some("/nessa/agents/codex/bin/codex"))).with_removal(
            Arc::new(Suspended(suspended.clone())),
            Arc::new(sign_outs.clone()),
        ),
    )
}

fn removed_with(shared: &Shared, id: &AgentAccountId) -> Option<LogoutOutcome> {
    shared
        .world()
        .changes
        .iter()
        .find_map(|evidence| match evidence.change {
            AccountChange::Removed { logout } if &evidence.account == id => Some(logout),
            _ => None,
        })
}

/// `MarkRemoving`, `ProtectDefault`: a removal is the owner's, at the
/// revision they read; from the mark on, nothing but its logout opens it.
#[test]
fn a_removal_marks_the_owners_account_at_the_revision_read_and_closes_it_to_openings() {
    let shared = Shared::default();
    let accounts = Arc::new(registry(&shared));
    let made = accounts
        .add(add("p1", AgentId::CODEX, "Work", AccountKind::Folder, "r1"))
        .expect("add");
    accounts
        .set_default(&caller("p1"), AgentId::CODEX, made.id())
        .expect("default");
    let refused = |who: &str, id: &AgentAccountId, revision| {
        accounts
            .remove(&caller(who), AgentId::CODEX, id, revision)
            .err()
    };
    assert_eq!(
        refused("p1", &AgentAccountId::default_account(), 0),
        Some(AccountCommandError::Forbidden)
    );
    assert_eq!(
        refused("p2", made.id(), made.revision()),
        Some(AccountCommandError::NotFound)
    );
    assert_eq!(
        refused("p1", made.id(), made.revision() + 5),
        Some(AccountCommandError::RevisionMoved(made.revision()))
    );
    let marked = accounts
        .remove(&caller("p1"), AgentId::CODEX, made.id(), made.revision())
        .expect("marked");
    assert_eq!(
        (marked.state(), marked.revision()),
        (AccountState::Removing, made.revision() + 1)
    );
    assert_eq!(
        accounts.remove(&caller("p1"), AgentId::CODEX, made.id(), made.revision()),
        Ok(marked.clone()),
        "a retry answers the account being removed"
    );
    assert!(shared.world().defaults.is_empty(), "its default is cleared");
    assert!(accounts
        .admit(AgentId::CODEX, made.id(), OpeningPurpose::Turn)
        .is_err());
    assert_eq!(
        accounts.launch(AgentId::CODEX, made.id()).err(),
        Some(AccountCommandError::NotActive)
    );
    assert_eq!(
        accounts.removals_left(),
        Ok(vec![(AgentId::CODEX, made.id().clone())])
    );
}

/// `Logout`, `Delete`, `SweepAfter`: a folder account's sign-out runs on its
/// own folder, then its folder and row go, with how the sign-out ended.
#[test]
fn a_finished_removal_signs_the_folder_out_then_deletes_folder_and_row() {
    let shared = Shared::default();
    let sign_outs = SignOuts::default();
    let suspended = Arc::new(Mutex::new(Vec::new()));
    let accounts = removing_registry(&shared, &sign_outs, &suspended);
    let made = accounts
        .add(add("p1", AgentId::CODEX, "Work", AccountKind::Folder, "r1"))
        .expect("add");
    let home = accounts
        .launch(AgentId::CODEX, made.id())
        .expect("launch")
        .home
        .expect("home");
    accounts
        .remove(&caller("p1"), AgentId::CODEX, made.id(), made.revision())
        .expect("marked");
    assert_eq!(
        accounts.finish_removal(AgentId::CODEX, made.id()),
        Ok(Some(LogoutOutcome::Done))
    );
    assert_eq!(
        *suspended.lock().expect("suspended"),
        vec![(AgentId::CODEX, made.id().clone())]
    );
    assert_eq!(
        sign_outs.0.lock().expect("ran").ran,
        vec![SignOutCommand {
            program: "/nessa/agents/codex/bin/codex".into(),
            args: vec!["logout".to_owned()],
            home: ("CODEX_HOME".to_owned(), home),
            removed: vec!["CODEX_API_KEY".to_owned(), "OPENAI_API_KEY".to_owned()],
        }]
    );
    let world = shared.world();
    assert!(!world.folders.contains(&(AgentId::CODEX, made.id().clone())));
    assert!(world.rows.iter().all(|(row, _)| row.id() != made.id()));
    assert!(world.processes.is_empty(), "the logout's record is gone");
    drop(world);
    assert_eq!(removed_with(&shared, made.id()), Some(LogoutOutcome::Done));
    assert_eq!(
        accounts.finish_removal(AgentId::CODEX, made.id()),
        Ok(Some(LogoutOutcome::Skipped)),
        "a removal finished already only sweeps its own path"
    );
    assert_eq!(accounts.removals_left(), Ok(Vec::new()));
}

/// `Delete` after `Logout`: a sign-out whose group may still run keeps its
/// record, and the folder and row stay until that group is gone.
#[test]
fn a_removal_keeps_the_folder_while_the_sign_outs_group_may_run() {
    let shared = Shared::default();
    let groups = Groups::default();
    let sign_outs = SignOuts::default();
    sign_outs.0.lock().expect("sign-outs").group = Some(400);
    {
        let mut world = groups.world();
        world.leaders.insert(400, 9);
        world.stuck.insert(400);
    }
    let accounts = Arc::new(
        registry_in_run(&shared, &groups, "7/run-1")
            .with_programs(Arc::new(Programs(
                Ok(Some("/nessa/agents/codex/bin/codex".into())),
                None,
            )))
            .with_removal(Arc::new(NoIdleHarnesses), Arc::new(sign_outs.clone())),
    );
    let made = accounts
        .add(add("p1", AgentId::CODEX, "Work", AccountKind::Folder, "r1"))
        .expect("add");
    accounts
        .remove(&caller("p1"), AgentId::CODEX, made.id(), made.revision())
        .expect("marked");
    let finishing = {
        let accounts = accounts.clone();
        let id = made.id().clone();
        std::thread::spawn(move || accounts.finish_removal(AgentId::CODEX, &id))
    };
    nessa_timer::clock::os::sleep(REMOVAL_RECHECK * 3);
    {
        let world = shared.world();
        assert_eq!(world.processes.len(), 1, "the sign-out's record stays");
        assert!(
            world.folders.contains(&(AgentId::CODEX, made.id().clone())),
            "the folder stays while the group may use it"
        );
        assert!(world.rows.iter().any(|(row, _)| row.id() == made.id()));
    }
    {
        let mut world = groups.world();
        world.stuck.remove(&400);
        world.leaders.remove(&400);
    }
    assert_eq!(
        finishing.join().expect("joined"),
        Ok(Some(LogoutOutcome::Done))
    );
    let world = shared.world();
    assert!(world.processes.is_empty());
    assert!(!world.folders.contains(&(AgentId::CODEX, made.id().clone())));
    assert!(world.rows.iter().all(|(row, _)| row.id() != made.id()));
}

/// `WaitLeases`: the logout waits for a running turn's lease.
#[test]
fn a_removal_waits_for_the_running_opening_on_its_account() {
    let shared = Shared::default();
    let sign_outs = SignOuts::default();
    let suspended = Arc::new(Mutex::new(Vec::new()));
    let accounts = removing_registry(&shared, &sign_outs, &suspended);
    let made = accounts
        .add(add("p1", AgentId::CODEX, "Work", AccountKind::Folder, "r1"))
        .expect("add");
    let turn = accounts
        .admit(AgentId::CODEX, made.id(), OpeningPurpose::Turn)
        .expect("turn");
    accounts
        .remove(&caller("p1"), AgentId::CODEX, made.id(), made.revision())
        .expect("marked");
    assert!(
        accounts
            .admit(AgentId::CODEX, made.id(), OpeningPurpose::Logout)
            .is_err(),
        "no logout while another lease holds the account"
    );
    let finishing = {
        let accounts = accounts.clone();
        let id = made.id().clone();
        std::thread::spawn(move || accounts.finish_removal(AgentId::CODEX, &id))
    };
    nessa_timer::clock::os::sleep(REMOVAL_RECHECK * 2);
    assert!(sign_outs.0.lock().expect("ran").ran.is_empty());
    assert!(shared
        .world()
        .folders
        .contains(&(AgentId::CODEX, made.id().clone())));
    assert_eq!(
        accounts.finish_removal(AgentId::CODEX, made.id()),
        Ok(None),
        "one removal runs per account"
    );
    drop(turn);
    assert_eq!(
        finishing.join().expect("joined"),
        Ok(Some(LogoutOutcome::Done))
    );
    assert_eq!(sign_outs.0.lock().expect("ran").ran.len(), 1);
}

/// An API key account has nothing to sign out: its key goes with it. A
/// failed sign-out still removes the account and records that it failed.
#[test]
fn a_key_account_loses_its_key_and_a_failed_sign_out_is_recorded() {
    let shared = Shared::default();
    let sign_outs = SignOuts::default();
    sign_outs.0.lock().expect("world").fail = true;
    let suspended = Arc::new(Mutex::new(Vec::new()));
    let accounts = removing_registry(&shared, &sign_outs, &suspended);
    let keyed = accounts
        .add(add("p1", AgentId::CLAUDE, "Key", AccountKind::ApiKey, "r1"))
        .expect("add");
    let keyed = accounts
        .set_key(set_key(
            &caller("p1"),
            AgentId::CLAUDE,
            keyed.id(),
            "sk-one",
            keyed.revision(),
            "k1",
        ))
        .expect("keyed");
    let folder = accounts
        .add(add("p1", AgentId::CODEX, "Work", AccountKind::Folder, "r2"))
        .expect("add");
    for made in [&keyed, &folder] {
        accounts
            .remove(&caller("p1"), made.agent(), made.id(), made.revision())
            .expect("marked");
    }
    assert_eq!(
        accounts.finish_removal(AgentId::CLAUDE, keyed.id()),
        Ok(Some(LogoutOutcome::Skipped))
    );
    assert_eq!(key_in(&shared, &keyed), None);
    assert!(sign_outs.0.lock().expect("ran").ran.is_empty());
    assert_eq!(
        accounts.finish_removal(AgentId::CODEX, folder.id()),
        Ok(Some(LogoutOutcome::Failed))
    );
    assert_eq!(
        removed_with(&shared, folder.id()),
        Some(LogoutOutcome::Failed)
    );
    assert_eq!(accounts.removals_left(), Ok(Vec::new()));
}

/// A removal the gateway stopped in the middle is still owed at the next
/// start, and carries on from its logout.
#[test]
fn a_removal_marked_before_a_restart_is_carried_on_after_it() {
    let shared = Shared::default();
    let made = registry(&shared)
        .add(add("p1", AgentId::CODEX, "Work", AccountKind::Folder, "r1"))
        .expect("add");
    registry(&shared)
        .remove(&caller("p1"), AgentId::CODEX, made.id(), made.revision())
        .expect("marked");
    let sign_outs = SignOuts::default();
    let accounts = removing_registry(&shared, &sign_outs, &Arc::new(Mutex::new(Vec::new())));
    assert!(
        shared
            .world()
            .folders
            .contains(&(AgentId::CODEX, made.id().clone())),
        "the start sweep keeps a removing account's folder"
    );
    for (agent, id) in accounts.removals_left().expect("left") {
        assert_eq!(
            accounts.finish_removal(agent, &id),
            Ok(Some(LogoutOutcome::Done))
        );
    }
    assert!(shared
        .world()
        .rows
        .iter()
        .all(|(row, _)| row.id() != made.id()));
}

#[test]
fn spec_agent_040_sign_in_across_retire() {
    let shared = Shared::default();
    let catalog = listing(&[AgentId::CLAUDE, AgentId::CODEX]);
    let accounts = registry_on(&shared, &Groups::default(), "7/run-1", catalog.clone());
    let made = accounts
        .add(add("p1", AgentId::CODEX, "Work", AccountKind::Folder, "r0"))
        .expect("a listed agent signs in");
    let folders = shared.world().folders.len();
    retire_all_but(&catalog, &[AgentId::CLAUDE]);
    assert_eq!(
        accounts.add(add("p1", AgentId::CODEX, "Work", AccountKind::Folder, "r0")),
        Ok(made.clone())
    );
    assert_eq!(
        accounts.add(add("p1", AgentId::CODEX, "Home", AccountKind::Folder, "r1")),
        Err(AccountCommandError::AgentUnavailable)
    );
    assert_eq!(shared.world().folders.len(), folders);
    assert_eq!(
        accounts
            .sign_in_command(&caller("p1"), AgentId::CODEX, made.id())
            .map(drop),
        Err(AccountCommandError::AgentUnavailable)
    );
    accounts
        .add(add(
            "p1",
            AgentId::CLAUDE,
            "Work",
            AccountKind::Folder,
            "r2",
        ))
        .expect("a listed agent still signs in");
}

#[test]
fn spec_agent_034_a_retired_agents_rows_and_folders_survive_start() {
    let shared = Shared::default();
    let made = registry(&shared)
        .add(add("p1", AgentId::CODEX, "Work", AccountKind::Folder, "r1"))
        .expect("add");
    let rows = shared.world().rows.len();
    let accounts = registry_on(
        &shared,
        &Groups::default(),
        "7/run-2",
        listing(&[AgentId::CLAUDE]),
    );
    accounts
        .start()
        .expect("a start with a retired agent's rows");
    assert_eq!(shared.world().rows.len(), rows);
    assert!(shared
        .world()
        .folders
        .contains(&(AgentId::CODEX, made.id().clone())));
    assert!(accounts
        .list(&caller("p1"))
        .expect("list")
        .iter()
        .all(|view| view.account.agent() == AgentId::CLAUDE));
}

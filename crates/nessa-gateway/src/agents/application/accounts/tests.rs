use super::*;
use crate::agents::domain::accounts::AccountState;
use nessa_types::agents::launch::{OpeningLease, OpeningPurpose};
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct World {
    rows: Vec<(AgentAccount, Option<String>)>,
    defaults: Vec<(PrincipalId, AgentId, AgentAccountId)>,
    folders: BTreeSet<(AgentId, AgentAccountId)>,
    folder_at_insert: Vec<bool>,
    fail_insert: bool,
    processes: std::collections::BTreeMap<i64, Recorded>,
    next_sequence: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Recorded {
    agent: AgentId,
    account: AgentAccountId,
    purpose: &'static str,
    run: String,
    spawned: Option<(u32, u64)>,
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
                    .push((AgentAccount::default_of(agent, label.clone()), None));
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
    ) -> Result<Option<AgentAccount>, AccountStoreFailed> {
        Ok(self
            .world()
            .rows
            .iter()
            .find(|(row, request)| {
                row.owner() == Some(owner) && request.as_deref() == Some(request_id)
            })
            .map(|(row, _)| row.clone()))
    }

    fn insert(
        &self,
        account: &AgentAccount,
        request_id: &str,
    ) -> Result<Inserted, AccountStoreFailed> {
        let mut world = self.world();
        let has_folder = world
            .folders
            .contains(&(account.agent(), account.id().clone()));
        world.folder_at_insert.push(has_folder);
        if world.fail_insert {
            return Err(AccountStoreFailed);
        }
        let taken = world.rows.iter().any(|(row, _)| {
            row.agent() == account.agent()
                && row.owner() == account.owner()
                && row.label() == account.label()
        });
        if taken {
            return Ok(Inserted::LabelTaken);
        }
        world
            .rows
            .push((account.clone(), Some(request_id.to_owned())));
        Ok(Inserted::Committed)
    }

    fn rename(
        &self,
        owner: &PrincipalId,
        agent: AgentId,
        id: &AgentAccountId,
        label: &AccountLabel,
        expected_revision: u64,
    ) -> Result<Renamed, AccountStoreFailed> {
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
            return Ok(Renamed::RevisionMoved);
        }
        let renamed = row.renamed(label.clone());
        world.rows[index].0 = renamed.clone();
        Ok(Renamed::Committed(renamed))
    }

    fn set_default(
        &self,
        owner: &PrincipalId,
        agent: AgentId,
        id: &AgentAccountId,
    ) -> Result<DefaultSet, AccountStoreFailed> {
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
        world
            .defaults
            .retain(|(person, of, _)| !(person == owner && *of == agent));
        world.defaults.push((owner.clone(), agent, id.clone()));
        Ok(DefaultSet::Committed)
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
    fn end(&self, group: u32) {
        let mut world = self.world();
        world.leaders.remove(&group);
        world.orphaned.remove(&group);
        world.ended.push(group);
    }
}

impl AccountFolders for Shared {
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

/// The owner manages their own accounts; anyone sees and chooses default;
/// only an admin renames it; a refused owner (`blocked`) manages nothing.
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
                None => what != AccountManagement::Rename || caller.role == "admin",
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

fn registry_in_run(shared: &Shared, groups: &Groups, run: &str) -> AgentAccounts {
    let accounts = AgentAccounts::new(
        Box::new(shared.clone()),
        Box::new(Owners),
        Box::new(shared.clone()),
        Box::new(Counter(Mutex::new(shared.world().rows.len() as u32 * 100))),
        vec![AgentId::CLAUDE, AgentId::CODEX],
        AdmissionParts {
            records: Box::new(shared.clone()),
            groups: Box::new(groups.clone()),
            gateway_run: run.to_owned(),
            now_ms: || 1_000,
        },
    );
    accounts.start().expect("start");
    accounts
}

fn caller(id: &str) -> AccountCaller {
    AccountCaller {
        principal: person(id),
        role: "member".to_owned(),
        active: true,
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
        owner: person(owner),
        role: "member".to_owned(),
        active: true,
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
    let accounts = registry(&shared);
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
        Err(AccountCommandError::RevisionMoved)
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
    refused.active = false;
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
/// admits only its removal's logout; a gone one admits nothing.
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
    let logout = accounts
        .admit(AgentId::CODEX, made.id(), OpeningPurpose::Logout)
        .expect("the removal's logout");
    assert_eq!(accounts.leases_on(AgentId::CODEX, made.id()), 2);
    drop((eraser, logout));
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

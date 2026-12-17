# Enterprise membership and views

## User intent

Saurav (2026-12-06): "I do want to have a concept of an enterprise, and that
has several organizations ... if most companies have one enterprise, one org,
and several teams, then we can fit that easily. And if they have one company,
three different orgs, which might have different isolation criteria within the
orgs, we can handle that properly ... We do need that shim layer on top of
organizations to say which organizations belong to which company." He chose
the shape where the enterprise owns who a person is (Slack Enterprise Grid),
and asked for a plan with contracts and parallel work streams before code.

The goal: one enterprise above one or more organizations, without weakening
the organization as the boundary of work, keys, budgets and audit. A solo
organization must keep working exactly as today. The suggested approach ("a
shim layer") holds: this feature is that layer, plus each organization's
signed copy of it.

This feature owns which organizations an enterprise holds, and how an
organization keeps its copy of enterprise facts current. Contracts:
`docs/design/enterprise-layer/contracts.md`. Decision record:
`docs/adr/todo/1884-enterprise-above-organizations.md`. Tracking issue:
nessa-agent#1884.

## Requirements

- **ENTORG-001** [model]: An organization is joined to exactly one enterprise at every moment; joining needs an enterprise admin's invite and the organization admin's acceptance of that same invite, an acceptance is never reused, and an organization whose leave finishes is at once an enterprise of one.
  Model rules: enterprise-org-set#OneEnterprisePerOrg, enterprise-org-set#EveryOrgInOneEnterprise, enterprise-org-set#JoinNeedsBothSides, enterprise-org-set#AcceptanceNotReused, enterprise-org-set#InviteUsedOnce
- **ENTORG-002** [model]: Every enterprise change commits only against the revision its writer read, and the revision never goes down.
  Model rules: enterprise-org-set#NoLostUpdate, enterprise-org-set#RevisionNeverLowered
- **ENTORG-003** [property]: The authority's one write rule, `decide`, answers by the order contracts section 3 states, and every commit writes exactly what that section says (including the enterprise of one a join retires and a finished leave creates), for every change over a small domain of orgs, invites, people and revisions, from every record reachable within five changes of a new served enterprise or of one holding two joined organizations.
- **ENTORG-004** [model]: An organization applies only a view signed by its pinned enterprise key (or a key that key rotated in), and only a newer one: a higher revision, or the same revision signed later. Its held revision never goes down, and nothing a view it applied removed is ever treated as present again.
  Model rules: enterprise-view#OnlyPinnedKeyAccepted, enterprise-view#ViewNeverGoesBack, enterprise-view#RemovalAppliedSticks, enterprise-view#QuietEnterpriseStaysFresh
- **ENTORG-005** [model]: While the held view is past its maximum age, the organization admits no visitor, vouches for no one, grants no cross-organization share and ends every visitor session, and age alone never refuses its own members.
  Model rules: enterprise-view#CrossOrgNeedsFreshView, enterprise-view#OldViewEndsVisitors, enterprise-view#OwnMembersNotCutByAge, enterprise-visitor-session#VouchNeedsFreshView, enterprise-cross-org-share#GrantNeedsFreshView
- **ENTORG-006** [property]: `view_for(org)` over a small domain of orgs, people, policies and needs sends exactly the records, membership rows and team names the contract's filter allows, and nothing else.
- **ENTORG-007**: Every adapter of `EnterpriseStore` (memory, SQLite, Postgres) answers as `decide` does, and commits exactly one of several changes racing on one revision.
  Required scenarios: contract-memory, racing-changes-memory, contract-sqlite, racing-changes-sqlite, contract-postgres, racing-changes-postgres
- **ENTORG-008**: An organization joins an enterprise and leaves it again through the product methods, with the key proof checked, a second enterprise's join refused while the first holds it, and the organization working as an enterprise of one afterwards.
  Required scenarios: join-two-orgs, join-refused-while-held, leave-becomes-solo, invite-expired, acceptance-for-old-invite-refused, join-refused-identity-mismatch
- **ENTORG-009**: A solo organization behaves exactly as today: no new process, no new sign-in, the same people, shares and settings, and `enterprise.status` shows an enterprise of one.
  Required scenarios: fresh-local-gateway, fresh-hosted-gateway, status-of-one
- **ENTORG-010**: With the authority unreachable past the view's maximum age, an organization keeps serving its own members, refuses cross-organization work with `enterprise_view_too_old`, and recovers on the next signed view.
  Required scenarios: authority-down, authority-back
- **ENTORG-011** [model]: A finished leave keeps every person the organization bound, with the same id and record. The store keeps one carried set per organization: a bind by the organization adds the person (while Joined or Leaving), a join sets it to the people the join listed, and a leave or removal adds every member of the kept publication in the same commit. The enterprise of one a finished leave makes holds exactly that set. A Leaving organization cannot publish. A person added from the directory is kept only if a publication listed them before the leave started; the organization's link publishes before it asks to leave (held by ENT-2b), so its own leave keeps all its members. Nobody else is carried: not a member dropped before the last publication, not a person another organization bound.
  Model rules: enterprise-leave-carry#KeepsEveryoneBound, enterprise-leave-carry#KeepsLastPublication, enterprise-leave-carry#KeepsNobodyElse
  Required scenarios: bound-while-leaving, leave-hands-over, last-publication-kept, join-listed-kept, dropped-member-left-behind, other-binds-left-behind
- **ENTORG-012** [model]: A join never undoes a standing decision. The store reads who holds the organization inside the join, with each person's standing in the enterprise of one, and refuses the join with `standing_relaxed` while any listed person is less restricted in the destination (Active, then Suspended, then Removed).
  Model rules: enterprise-join-standing#JoinKeepsStanding
  Required scenarios: suspended-after-acceptance, removed-after-acceptance, stricter-destination-joins

## Plan

- [x] `model` EnterpriseOrgSet and EnterpriseView with negative controls (E0a).
- [x] `contracts` domain types, `decide`, `view_for`, `apply_view`, wire schema and vectors, in-memory authority with Cedar (E0b).
- [x] `model` AuthorityStoreWrite with negative controls: one write row, fence and audit inside the transaction, retired ids kept (E1a).
- [x] `authority` SQL stores on SQLite and Postgres with the shared store suite (E1a).
- [ ] `authority` signer and key rotation, `nessa enterprise serve`, embedded composition (E1b, E1c).
- [x] `model` OrgLeaveCarry and JoinStanding with negative controls (E2, the two handoff rules).
- [x] `handoff` a finished leave carries exactly the carried set; a join keeps standings (E2, PR ENT-2a).
- [ ] `handoff-link` the organization's link publishes before it asks to leave (model rule enterprise-leave-carry#OwnLeaveKeepsMembers, E2, PR ENT-2b).
- [x] `org-link-cache` the view cache, the maximum-age gate, `SiblingTrust.vouches`, the link's refresh and `enterprise.status` from the gateway's embedded enterprise of one (E2, PR ENT-2b). A gateway without native enrollment has no organization key yet, so it answers `enterprise_not_configured`; scenario fresh-local-gateway stays open until the gateway key is restored outside native enrollment.
- [ ] `org-link` join and leave from the organization side, publication, `org.policy.*`, the served-authority feed (E2, after ENT-1c's client).
- [ ] `stress` eval stories `enterprise-of-one`, `enterprise-join`, `authority-down` in `verification/eval/enterprise/stories/` (placeholders from E0b; filled by E1 and E2).

## Adversarial review

See `docs/design/enterprise-layer/contracts.md` section "Review". Model
findings folded in before review: an acceptance carried over to a later join
(now void once refused, expired, withdrawn or used); a Left organization had
no enterprise (now an enterprise of one in the same step); a quiet enterprise
aged out (now re-signed at the same revision); live visitor sessions on an
old view (now ended).

## Verification

Models: `docs/state/services/enterprise/org-set.md` and `view.md`, controls in
`scripts/state-docs/probes/org-set.mjs` and `view.mjs`.

- ENTORG-003: `prop_entorg_003` in `crates/nessa-enterprise/tests/decide.rs`
  walks every record reachable within five changes (enterprises of one
  included), compares each answer of `decide` with an oracle written from the
  stated order, and checks each commit's writes against section 3.
- ENTORG-006: `prop_entorg_006` in `crates/nessa-enterprise/tests/view.rs`
  checks every field of `view_for` (people, rows, teams, team members, offers,
  entries, recovery) against the filter written from section 3, over every
  combination of the small domain.
- ENTORG-007: `spec_entorg_007_contract_{memory,sqlite,postgres}` (each store
  answers as `decide`) and `spec_entorg_007_racing_changes_{memory,sqlite,postgres}`
  (four changes on one revision from four threads: one commits, the rest
  conflict) in `crates/nessa-enterprise/tests/authority.rs`, where every other
  authority test also runs on all three stores (`memory::`, `sqlite::`,
  `postgres::`). `prop_entorg_007_sql_answers_as_memory_{sqlite,postgres}`
  runs 24 seeded programs of 60 changes each against the memory store and a
  SQL store and requires the same answers, records, versions, audit logs,
  holders and views, and that the programs commit joins, leaves, finished
  leaves, binds, publications and offers. SQL only: a deposed replica commits
  nothing, a failed audit insert rolls the whole change back, everything
  survives a restart, and a bind racing a join loses nobody. A stored audit body that no transition makes (a founding that commits, a denied request that changes something, a commit that is not the next revision of the enterprise asked, a retirement or split naming another source) is refused on read by `AuditEntry::restored`, the one constructor the codec uses (`a_stored_audit_entry_that_no_transition_makes_is_refused`). A request can hold only values the audit reads back: revisions, times, a publication's revision and the people joining are domain types with the codec's ranges (`a_request_value_the_audit_could_not_read_back_cannot_be_built`), and the store writes no audit entry that does not read back as written, answering unavailable instead (`an_audit_entry_that_would_not_read_back_is_never_written`). Model:
  `docs/state/services/enterprise/authority-store-write.md`, controls in
  `scripts/state-docs/probes/authority-store-write.mjs`. The whole crate runs in
  the `conversation-checks` job of `local-auth.yml`, against its Postgres service.
- ENTORG-009: `verification/eval/enterprise/stories/enterprise-of-one.ts` (status-of-one, a local gateway with native enrollment, capability `enterprise.status`); the gateway's `enterprise::tests` cover the cache, the maximum age and `status_of`.
- ENTORG-011: `spec_entorg_011_*` in `crates/nessa-enterprise/tests/handoff.rs`
  run each scenario through the in-memory authority; `prop_entorg_003` also
  computes each change's carried set on its own (a bind adds the binder's
  person outside an enterprise of one, a join sets the listed people, a
  leave or removal adds the kept publication's members, a finished leave
  clears it, nothing else changes it) and checks every finished leave holds
  exactly that set. Model: `leave-carry.md`, controls in
  `scripts/state-docs/probes/leave-carry.mjs`.
- ENTORG-012: `spec_entorg_012_*` in `crates/nessa-enterprise/tests/handoff.rs`;
  `prop_entorg_003` compares each join with holders whose standings are Active,
  Suspended and Removed. Model: `join-standing.md`, controls in
  `scripts/state-docs/probes/join-standing.mjs`.
- Wire: `crates/nessa-enterprise/tests/wire.rs` and
  `scripts/enterprise-vectors.test.mjs` hold the Rust decoder and the schema
  `protocol/enterprise/v1.json` to the same vectors.

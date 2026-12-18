# Enterprise above organizations: contracts

This file is the one authority for the types, ports, wire, product methods and
rules every enterprise stream builds against (nessa-agent#1884). Decision
record: [1884](../../adr/todo/1884-enterprise-above-organizations.md). Feature
files with each rule's check: `design/features/enterprise/`. State pages and
models: [enterprise](../../state/services/enterprise/README.md). A stream that
changes a contract changes this file in the same pull request. Based on
nessa-agent main `4debd654`.

The name is unrelated to `docs/design/logical-gateway/enterprise-contracts.md`,
which holds the logical-gateway phases P2 and P3 for one organization.

## 1. Fact and authority

Each fact has one writer. Everything else reads it and keeps no copy that
decides anything.

| Fact | Authority | Today |
|---|---|---|
| Enterprise id, name, enterprise admins, default rule | Enterprise authority | does not exist |
| Member organizations and their state (Joined, Leaving, Left; an invited organization is an open `Invite`, not a row) | Enterprise authority | one org link per gateway, `org_links` slot 1 |
| An organization's statement keys and address | The organization. It proves its keys at join and publishes later keys (a rotation signed by its old key, as Track G `KeyRotation`) and its `ServedOrigin` in its publication | `org_statement.rs` `KeyRotation`; `ServedOrigin` |
| Sign-in source (issuer, client, membership source, directory sync cursor) | Enterprise authority. In an enterprise of one, the embedded authority takes it from the deployment's `NESSA_IDENTITY_*` settings, as today. A gateway of a served enterprise takes it only from its view and refuses `NESSA_IDENTITY_*` settings at start | per deployment, `nessa-gateway/src/env/hosted_identity.rs` |
| Person id, bindings (issuer, client, subject), verified email, display name, standing (Active, Suspended, Removed) | Enterprise authority. It mints the id. A feed or listing sync writes only these, never a role | per org registry, `nessa-auth` `registry/external.rs`, `people.rs` |
| Membership of a person in an organization, and role (admin, member) | Organization registry, the only writer. The enterprise never writes a role: `person.recoverAdmin` is a signed request the organization applies itself | `Registry.memberships` (stays) |
| Teams and team closure | Organization registry | `registry/groups.rs` (stays) |
| Content, shares, credentials, keys, budgets, ledger, audit | Organization | unchanged |
| Organization rule: directory Listed or Hidden, sharing out On or Off, sharing in On or Off | Organization admin, in the organization's registry | `Registry.org_rules` and its transitions (ENT-2c) |
| What an organization publishes: members, admins, team names, members of teams it is asked for, rule, needs, keys, address | Organization, by its publication revision | does not exist |
| Publication kept per organization | Enterprise authority keeps the newest | does not exist |
| An organization's view (signed copy of enterprise facts for that organization) | Enterprise authority signs it; the organization's view cache holds it and decides from it | does not exist |
| Offer: "B shared something with person p, or with team t of A" | Resource organization B; the enterprise only carries it to the subject's organizations | `share.offers` for one linked org |
| Who pays a turn a visitor drives | The resource organization's leader at turn admission, as `TeamTurnFacts` today (logical-gateway contracts §0): the chat's owning team, falling back to the organization | `TeamTurnFacts` |
| Visitor statement | The person's home organization signs it | Track G `OrgStatement` `GuestSession` |
| Visitor session | Resource organization's roster | `GuestRoster` |

The enterprise never decides access to an organization's work. The resource
organization decides in Cedar; the home organization decides whether to vouch,
also in Cedar (section 4).

A member's principal: after E3 the enterprise mints principal ids for people,
so a person's `PrincipalId` is their `PersonId` in every organization of the
enterprise. Track G `org:<org>/<principal>` and a visitor's
`org:<home>/<person>` then use the same id space. Places keyed on it today, to
be checked by E3: share rows (`resource_shares.subject_id`), `TurnAccounts.person`,
the session journal, Cedar `Person` entities, group membership rows, and
`person_renames`.

## 2. Types (crate `nessa-enterprise`, domain layer, no I/O dependencies)

```
EnterpriseId        opaque bounded string, minted with the enterprise
Revision            u64, 1 ..= 2^53-1, one sequence per enterprise
PersonId            opaque bounded string, minted by the enterprise ("pe_" + 26 base32)
Binding             { issuer: Issuer, client: ClientId, subject: Subject }
VerifiedEmail       an email the provider marked verified, lower-cased
Standing            Active | Suspended | Removed
PersonRecord        { id: PersonId, bindings: [Binding], email: Option<VerifiedEmail>,
                      display_name: PersonName, standing: Standing, changed_at: Revision }
OrgState            Joined | Leaving | Left   (an invite is not a state: it names no organization until accepted)
OrgPolicy           { directory: Listed | Hidden, sharing_out: On | Off, sharing_in: On | Off }
OrgEntry            { organization: OrganizationId, name, statement_keys: [DeviceKey] (1..=4),
                      origin: Option<HttpOrigin>, state: OrgState, effective_policy: OrgPolicy }
Invite              { id: InviteId, enterprise, organization_name, issued_by: PersonId,
                      expires_at_ms, state: Open | Used | Withdrawn | Expired }
Acceptance          { invite: InviteId, enterprise: EnterpriseId, organization,
                      current_enterprise: EnterpriseId, keys, origin,
                      people: [{ person: PersonId, binding: Binding }] }
                    (the proof, a signature by one of `keys`, travels beside it on the wire)
ShareSubject        Person(PersonId) | Team { organization: OrganizationId, group: GroupId }
OrgPublication      { organization, revision: u64, policy: Option<OrgPolicy>,
                      members: [PersonId], admins: [PersonId], teams: [{ group: GroupId, name }],
                      team_members: [{ group: GroupId, members: [PersonId] }],
                      needs: [ShareSubject], keys: [DeviceKey], origin: Option<HttpOrigin> }
                    bounds: 10000 members, 1000 teams, 10000 needs; admins and team members
                    are members; a team member's team is a published team
Membership          { person: PersonId, organization: OrganizationId }
EnterpriseView      { enterprise, name: EnterpriseName, of_one: bool (derived from
                      who administers the enterprise, never stored), organization,
                      revision, issued_at_ms, max_age_ms,
                      identity: IdentitySource, policy: OrgPolicy (default),
                      orgs: [OrgEntry], people: [PersonRecord], memberships: [Membership],
                      teams: [{ organization, group, name }],
                      team_members: [{ organization, group, members: [PersonId] }],
                      offers: [{ resource_org, subject: ShareSubject, offer_revision }],
                      recovery: Option<{ person, at_revision }> }
                    (the signature travels beside the view on the wire; a held view is read
                    only: it is built from `ViewParts` and changed only by building another)
AuditEntry          { enterprise, actor, at_ms, cause: Founding | Request { enterprise,
                      before: Revision, change, permission }, outcome: Founded { revision } |
                      Committed { revision, retired, created } | SplitFrom { enterprise, revision }
                      | RetiredInto { enterprise, revision } | Refused(reason) }
                    (the domain's `AuditedRequest` builds every entry; a store only appends them)
VisitorStatement    a new `StatementKind::VisitorSession` of the Track G `OrgStatement`
                    (the `GuestSession` body is unchanged):
                    { person: PersonId, window_key: DeviceKey, toward: OrganizationId,
                      enterprise: EnterpriseId, view_revision: Revision,
                      registry_revision: u64, groups }
                    signed by the home organization, at most 5 minutes
```

`needs` lists every person and team the organization shares with, so a share
keeps working after the subject's organization hides. A need is accepted only
while the enterprise holds a live offer from that organization to that person
or team; it lapses when the offer is withdrawn.

Team needs: the enterprise tells each organization which of its own teams some
other organization holds an accepted team need for (in that organization's own
view, as `offers` whose subject is one of its teams). The organization then
publishes those teams' current members in `team_members`, and only those
teams. `view_for(X)` sends X the `team_members` of every team in X's accepted
needs, and the membership rows of those members for the team's organization,
whether that organization is Listed or Hidden. A team need for a team whose
organization publishes no `team_members` entry grants nothing. `view_revision` in a statement is for the journal only;
no admission check reads it. B keeps the newest statement it accepted per
(signer, person), by (`registry_revision`, `issued_at`) as Track G orders
statements (`org_statement::statement_newer`), and drops an older one, so a
replayed statement cannot bring back a team the home organization removed.

A visitor's principal is `org:<home>/<person-id>`, qualified by the signer, as
in Track G. The enterprise `PersonId` is a separate attribute of the session,
valid only while the resource organization's view lists that person as an
Active member of the signer. A share to a person matches on that attribute.

## 3. Pure rules

Each is one pure function in `nessa-enterprise::domain`, called by every
adapter inside its transaction.

- `decide(record, expected_revision, change, facts) -> Committed { record', retire, create } | Unchanged | Conflict | Refused(reason)`. `facts` carries the actor, the Cedar answer with the revision it was checked at, the time, and who holds an organization now (the store answers that inside the same transaction: alone in its enterprise of one, with each person that enterprise holds and their standing there; held by a served enterprise; or unknown). Order: conflict (expected is not the record's revision, or the Cedar answer was checked at another revision), forbidden (Cedar said no), then per change: enterprise of one (invite, withdraw invite, leave, remove organization, set the default rule, set the sign-in source, set admins and recover an admin have no meaning there; renaming, suspending, restoring and removing a person do), organization not free, invite unknown, spent or expired, acceptance stale, identity source mismatch, a standing the join would relax (`standing_relaxed`), not joined or not leaving, person unknown or removed, enterprise id taken, last enterprise admin, `Unchanged` when the change would write nothing (a publication no newer than the kept one included), organization keys not rotated (a publication whose keys differ from the organization's row: keys change only through a signed rotation, E2), and only then `revision_exhausted` past 2^53-1, else committed with the next revision. The commit holds every write, so a store only persists it: `retire` is the enterprise of one a joining organization leaves; `create` is the enterprise of one a finished leave makes. That new enterprise of one has the organization's name, the old enterprise's sign-in source, the organization's last publication (with no needs) and the unchanged records of every person the organization carries (its carried set: everyone it bound in this enterprise, everyone its join listed, and every member of the publication it held when it started leaving or was removed), so person ids are never remapped (from that commit on, each enterprise is the one writer of its own copy of those records: the copies are deliberate, and a later rejoin needs them to resolve to the same person again); the leaving organization's publication, recovery, its offers and offers to its teams leave the old record in the same commit, and the other organizations' needs are trimmed to the offers left. A join is an identity source mismatch unless every person the acceptance lists resolves, through a binding the enterprise's current sign-in source holds, to the same person id, and the acceptance lists every person the retiring enterprise of one holds; it is `standing_relaxed` while any of those people is less restricted here than in the enterprise of one (Active, then Suspended, then Removed), so a suspension or removal made after the acceptance is never undone. A bind by an organization in a served enterprise adds the person to its carried set (an existing person not yet carried by it commits only that; an enterprise of one keeps no carried set); Cedar `org.bind` decides which organizations may bind (Joined or Leaving). A join sets the carried set to the people it listed. A leave or removal adds the kept publication's members in the same commit. Nothing else changes the carried set, so a member dropped before the last publication, or a person another organization bound, is not carried. A Leaving organization cannot publish (`enterprise_not_joined`). An organization's link publishes its current membership before it asks to leave (E2). An acceptance is void once its invite is used, withdrawn or expired, or once it no longer names the organization's current enterprise. An organization that leaves or is removed goes through Leaving, and becomes an enterprise of one in the commit that finishes the leave.
- `view_for(record, org) -> EnterpriseView`. Sends a person record to X if the person is a member of X, or of a Joined Listed organization, or is in X's accepted needs (as a person, or as a member of a needed team of a Joined organization) and a member of a Joined organization. Sends a membership row for X, for Joined Listed organizations, and for Joined Hidden organizations only for those needed people. Sends `team_members` only for X's accepted team needs on Joined organizations. Never sends a Hidden organization's team names to another organization. Every Joined or Leaving organization's own entry (name, keys, state, rule) is sent, Listed or Hidden. Offers to X are person offers to X's members and team offers to X's teams; `recovery` is X's own.
- `accept_needs(record, org, needs)` keeps a need only while the record holds a live offer from that organization to that person or team.
- Offers keep a withdrawal mark per (resource organization, subject): a withdrawal at offer revision r ends any live offer at or below r and records r. With no live offer it records r only while the resource organization is held (Joined or Leaving) and the subject could be offered (otherwise `Unchanged`), so an organization cannot grow the record with made-up subjects; that still covers a withdrawal that arrives before its offer. An offer is `Unchanged` unless its revision is above both the live offer and the mark, and a mark never goes down. A finished leave turns the offers it ends into marks, so a replayed old offer never brings back a need. The marks live in one enterprise record: they are not copied into the enterprise of one a leave makes, so after an organization joins again it re-sends each share it still holds with a new share revision.
- The last-admin rule (§8 rule 7) holds in an enterprise of one too: a suspension or removal that would leave no active admin among the organization's published admins is refused when one was active before. Only the organization's own publication can change who its admins are.
- `apply_view(held, incoming, signed_by, pinned) -> Applied | Dropped(reason)`. `pinned` holds the enterprise and organization the view must name and the authority keys the organization pinned when it joined. Applies only a view signed by a pinned key, naming that enterprise and that organization (a first view too), with a higher revision than the held one, or the same revision and a later `issued_at`. The authority's key rotates by a rotation `{ from, to }`: one new key, signed by the key it replaces. `PinnedKeys::rotated(rotation)` replaces the pinned keys with `to` only when `from` is pinned and `to` is not a key it already knows, and remembers the keys it left as dropped (`PinnedKeys::restored(enterprise, organization, keys, dropped)` and `dropped()`; whoever stores the pinned keys keeps both lists), so a key a rotation replaced is never pinned again. Every new key is made fresh, so a replayed rotation starts at a key the organization no longer pins, and no issued-at order or expiry is needed (unlike Track G's `KeyRotation`; a stolen current key is outside the threat model either way). `signer::receive(held, signed, pinned)` (infrastructure; it checks the Ed25519 signatures) applies each kept rotation whose signature checks under its `from`, in order, then finds which pinned key signed the view and calls `apply_view`. When none did it answers `Dropped::BehindRotations` (`view_behind_rotations`) or `UnknownKey`; which, and why `BehindRotations` is never a reason to pin a key, is ENTORG-013 and the [key rotation model](../../state/services/enterprise/authority-key-rotation.md). `PinnedKeys::behind` (domain) holds the whole rule; `receive` only checks the signatures it is given. It answers the new pinned keys, the rotations it applied (for the organization's journal) and the view's outcome. `apply_view` and `rotated` are crate-private: `receive` is the only way an organization applies a view. Model: `AuthorityKeyRotation` owns which key the organization pins (`PinnedOnlyHonest`, `OldViewNeverBehind`, `GapOnlyPastTheChain`); `EnterpriseView` keeps one key and owns revision order and age.
- `fresh(held, now) = now - held.issued_at <= held.max_age`.
- `visitor_facts(view, held_statements, statement, now) -> VisitorFacts` computes, and decides nothing: signer Joined, person an Active member of the signer, statement toward this organization, statement current, statement newest for (signer, person), view fresh, signer's sharing in. Cedar decides from them (section 4).
- `vouch_facts(view, person, toward, now)`: target Joined, person an Active member here, view fresh. Cedar decides from them with the organization's own rule.
- `share_path(view, own_org, subject) -> bool`: whether a subject still has a path. Used to end shares on a view apply (rule 9); grants and access go through Cedar with it as a fact.

## 4. Cedar

Every allow or refuse goes through Cedar (CODING_STANDARDS "Policy goes through
Cedar"). The pure functions above only compute facts, passed as context:

| Decision | Policy set | New `@id` | Context it reads |
|---|---|---|---|
| Admit a visitor | `nessa-auth` guest admission (`adapters/cedar/guest_call`) | `visitor.admit` | `context.visitor` = the `VisitorFacts`; `context.ownPolicy` |
| Vouch for a member toward a sibling | organization policies | `visitor.vouch` | `context.vouch` = the vouch facts; `context.ownPolicy` |
| Grant, read, comment, use through a cross-organization share | `nessa-conversation` `shares.cedar`, `nessa-issues` policies | `share.cross_org_grant`, `share.cross_org_read`, `share.cross_org_comment`, `share.cross_org_drive` | `context.crossOrg` = { subjectOrg, bothJoined, ownSharingOut, subjectSharingIn, viewFresh, path } |
| Enterprise admin changes, joining, leaving, publishing, offers | enterprise authority policies (`nessa-enterprise/src/infrastructure/cedar/`) | `enterprise.manage`, `enterprise.recover_admin`, `org.own_link` (also `view`: an organization reads only its own view; `view` decides on identities only, because it is checked against the record read before the view's own read), `org.bind`, `authority.finish_leave` | the enterprise record's admins, the actor's standing, the target organization's state; checked at the record's revision |
| Organization rule | organization policies | `org.policy.set` | membership role |

Today about 70 permits require `principal.organization ==
resource.organization` (`shares.cedar`, `ownership.cedar`, `profiles.cedar`,
`readers.cedar`, `sandboxes.cedar`, `nessa-issues` policies). They stay: a
visitor's session carries the resource organization as its organization, as
Track G does today, and the new cross-organization permits add the
`context.crossOrg` conditions on top. E4 lists each permit it widens.

## 5. Ports

| Port | Side | Calls | Answers |
|---|---|---|---|
| `EnterpriseStore` | authority | `found(record, actor, now)`, `read(enterprise)`, `holder_of(org)`, `apply(enterprise, expected_revision, change, facts)`; reads answer `StoreUnavailable` when the store cannot be read, so a store that is down is never reported as an unknown enterprise; a publication is the change `Publish`. It persists the commit `decide` returns (record, retired and created enterprise of one) in one transaction, and refuses a created id that is taken (`enterprise_id_taken`); `found` creates an enterprise with the domain's `found` check and answers `Committed(revision)`, `Refused(enterprise_id_taken | org_already_in_enterprise)` or `Unavailable`. Every store runs the same steps, `application::transaction` (`apply_in`, `found_in`, `holder_of_in`, `view_in`), over its own `StoreTransaction`: it reads, decides, picks the audit entries and settles the answer once, and a store only says how to read records, whether an id was used, and how to write a commit. Which enterprise holds an organization is the pure rule `holder_among(org, records)` over the records that name it, sorted by id. A retire names the revision the decision read, and the store refuses it if the record moved. Every founding, commit and refusal appends its `AuditEntry` values in the same transaction, so no change is reported without its evidence and a failed audit write fails the commit (`Unchanged` and `Conflict` change no record, version or entry): a join also appends `RetiredInto` to the retired enterprise of one, and a finished leave appends `SplitFrom` to the enterprise of one it makes, both naming the same request. `audit(enterprise)` reads them back, and `record_at(enterprise, revision)` returns the record as it stood at any revision an entry names, so each entry's `before` and resulting revisions show what changed. A store that cannot write a change together with its entries answers `Unavailable` and commits nothing; the authority reports it (`unavailable` on the wire) and never reports success. The in-memory store writes both under one lock and cannot fail that way, and it keeps nothing past the process: durability is the SQL store (`infrastructure::sql`, SQLite or Postgres through `nessa-sql`), which takes the store's one write row first, checks the fence, reads what `decide` needs (the record and every record that names an organization the change asks about) and writes the record, its version, the retired and created enterprises, the organization index and the entries in that same transaction (model `AuthorityStoreWrite`). Records and audit entries are stored as one JSON body each by `infrastructure::sql::codec`, which reuses the wire's value shapes. An enterprise id is never used twice: an id that ever held a record or an entry is taken (`enterprise_id_taken`), so a retired enterprise keeps its log alone | `Committed(revision)`, `Unchanged`, `Conflict`, `Refused(reason)`, `UnknownEnterprise`, `Unavailable` |
| `EnterpriseFeed` | authority | `view(org, after: { enterprise, revision, issued_at_ms }?, now)`; `watch(org)` in E1 | `View`, `NotModified` (only when `after` names the organization's current enterprise and its current revision, and was issued less than half the maximum age ago, so a quiet enterprise re-signs before a view ages out: `not_modified` in `view.rs`), `NotHeld`, `Unavailable` (the store could not be read) |
| `EnterprisePolicyEvaluator` | authority | `evaluate(actor, change, record)` | allow or refuse, from Cedar |
| `EnterpriseIdSource` | authority | `person_id()`, `enterprise_id()`, `invite_id()` | a fresh id |
| `EnterpriseSigner` | authority | `sign(view)`, `current_key()`; signs the canonical bytes of the view (schema `Signing`, checked against the known Ed25519 answer in the vectors; a signed view is sent exactly as its canonical bytes, every list in the order the encoder writes it, and `decode_response` refuses a view that would decode to other bytes than were sent) under `SigningDomain` `nessa-enterprise-view/v1`, rotations over the canonical bytes of `{ from, to }` under `nessa-enterprise-rotation/v1`. `AuthoritySigner` sits on `nessa_secrets::RotatingSigner`, made with a fixed `RotationPolicy` (that domain, that body, `MAX_KEPT_ROTATIONS` kept): the private key and the kept rotations in one reserved deployment secret (`rotating-signer`, which no caller of the secret store can read, write or remove and a verify-only KMS grant cannot decrypt), written by compare-and-set under the deployment fence and opened again only when its revision moves. Rotation is not on the port: `AuthoritySigner::rotate(epoch, from)` answers no rotation when the keyring no longer holds `from` or moved before the write, and otherwise `KeyRotated { epoch, rotation, before, after }` (the keyring revisions), which `nessa enterprise rotate-key` (E1c) records with its initiator in the authority's audit | `SignedView { view, signature, rotations }`; `SignerFault::Unavailable` (the store or key service did not answer, or the leader was deposed) or `SignerFault::Damaged` (the keyring is missing or does not open) |
| `ViewCache` | organization | `held()`, `offer(signed view)` (through the `SignedViewCheck` port, whose `Ed25519ViewCheck` adapter is `signer::receive`, keeping the pinned keys it answers) | `Applied`, `Dropped(reason)` |
| `PersonDirectory` | organization | `resolve(binding)`, `person(id)`, `search(query, after)`, `teams(org)` | reads the held view only |
| `SiblingTrust` | organization | `vouches(signer, person, now)` | `Keys(..)`, `NotSibling`, `NotMember`, `ViewTooOld` |
| `AuthorityFeed` | organization | `view(org, after?)`: the gateway's side of `EnterpriseFeed`, signed | `View(signed)`, `NotModified`, `NotHeld`, `Unreachable` |
| `AuthorityApply` | organization | `apply(org, change)` with the organization as actor (`Publish`, `Leave`, later `Join`), `bind(org, binding, email?, displayName)` | `Committed`, `Unchanged`, `Refused(reason)`, `Busy` (contention outlasted the retries), `Unreachable` (store or transport down); `bind` answers `Bound(person)` in place of `Committed`/`Unchanged` |
| `OrganizationRegistry` | organization (`nessa-auth`) | `snapshot(org)`: registry revision, active people (admin or not, external subject, name), active teams with their closure members, rule; `set_rule(org, initiator, base revision, rule?)`, `note_leave(org, initiator, at)` and `settle_leave(org, noted revision, outcome)` (who asked to leave and what came of it: leaving, refused with its code, or unanswered) | a snapshot, or the new revision; `NotMember`, `RevisionConflict { revision }`, `Capacity`, `Unavailable` |

The embedded authority (enterprise of one) implements the authority ports in
the gateway process and has no wire.

The organization's link (`nessa-gateway` `enterprise::application::EnterpriseLink`,
as built in ENT-2c) reaches its authority only through `AuthorityFeed` and
`AuthorityApply`. Over the embedded enterprise of one these are
`InProcessFeed` and `InProcessApply`; a served authority's one client
adapter implements both (ENT-1c), and the composition root picks which. One
pass of the link: read the registry snapshot, take each member's binding
(issuer and client from the view's identity source, subject the external
sign-in subject or else the principal id), look it up among the people the
held view lists as this organization's members, bind each member it does not
find, then publish at the snapshot's registry revision (a member signed in under another issuer than the enterprise's identity source is skipped, never bound, and so is a member with no sign-in unless the enterprise's issuer is this gateway's own local issuer; an organization past the publication bounds publishes nothing and binds nobody), so the publication
revision is the registry revision and an older one is answered `Unchanged`.
The enterprise record is the only map from a member to a person; the gateway
keeps none. A pass whose content equals the last committed one sends nothing.
The link keeps no lifecycle state: whether it is Joined, Leaving or Left is the held view's `OrgEntry.state`, refreshed after every write. While Leaving a pass only binds (a Leaving organization cannot publish, and a
bind adds the person to its carried set). Before anything else `enterprise.leave` records in the registry who asked and when (`Registry.enterprise_leave_requests`, newest 512 kept), since the enterprise's own audit names only the organization, and once answered records the outcome on that same request; when that record fails (including when 512 newer requests trimmed the request away first, which `settle_leave` answers `Capacity`) the call answers `enterprise_unavailable` even if the leave committed (the view still says Leaving), and asking again records a new request with its outcome. It then holds the
registry fence from the snapshot through the publication's commit until the
leave is answered (at most 4 s, waiting for a pass already running included, under the registry's 5 s write wait so a waiting registry write still lands; then the link reads its state again and answers `leaving` or `enterprise_unavailable`), and sends
`Leave` only after the publication committed. The authority finishes a leave
no sooner than the view's maximum age after the `Leave` (or `RemoveOrg`)
commit, which the model `OrgLinkLeave` assumes; a second `enterprise.leave`
while Leaving answers the same.

**Leave due time (ENT-1c, ENTORG-020).** The commit that starts a leave
(`Leave` or `RemoveOrg` on a Joined organization) stamps
`OrgRow.leave_due_at_ms` = that commit's time + the store's maximum age then
in force + `LEAVE_MARGIN_MS` (`2 * CLOCK_SKEW_MS`). The commit's time is a
reading of the store's clock taken inside the write transaction, once the
write row is held; no caller passes a time to `EnterpriseStore::apply` or
`found`, so a request that waits across reads, retries and the queue for the
row cannot stamp an earlier time. A view read takes the same row (shared on
Postgres), so every Joined view was read before that reading. The record is the one
owner of the due time: it is kept exactly while the organization is Leaving,
survives restarts and leader changes, and nothing else derives it. A second
`Leave` or `RemoveOrg` while Leaving answers `Unchanged`, writes nothing and
keeps the due time (a due time past 2^53-1 is `revision_exhausted`). `FinishLeave` is refused `leave_not_due` unless the
deciding clock is strictly past the due time (a view is fresh through its
last millisecond, so a finish at the due time itself could meet a Joined view
in its last fresh moment). The margin covers clock skew: with every clock
within ±S of true time and `CLOCK_SKEW_MS` = 2S bounding any two clocks, a
Joined view stamped before the commit is fresh for any holder until at most
commit + MaxAge + 3S in true time, and the finisher acts no earlier than
due − S, so a margin of 4S suffices. A view's `issuedAtMs` is a clock reading
taken before the store read it is built from, so a view read before the
commit and signed later, even by a deposed replica, still expires before the
finish; the signer takes no epoch. Lowering the maximum age needs serve
stopped on every replica for at least the old maximum age, since views
issued under the old value outlive a due time stamped under the new one.
Model: [`AuthorityLeaveFinish`](../../state/services/enterprise/authority-leave-finish.md)
(`NoFreshJoinedAtFinish`, `FinishedOnce`, `DeposedNeverFinishes`,
`RepeatLeaveChangesNothing`), which `OrgLinkLeave` cites for its
`FinishAfterMaxAge` assumption.

## 6. Wire between an organization gateway and a served authority

New schema `protocol/enterprise/v1.json`, with vectors. The caller is an
organization gateway over mutual TLS with its workload identity, plus an
organization statement for calls that act for the organization.

As built in E0b (`nessa-enterprise::infrastructure::wire`, schema and vectors
agree with the Rust decoder; a case the schema cannot express is named so in
the vectors):

- `enterprise.view { organization, after?: { enterprise, revision, issuedAtMs } }` answers `{ kind: view, view, signature, rotations: [{ from, to, signature }] }` (at most `MAX_KEPT_ROTATIONS` rotations, oldest first, one unbroken chain to the signing key) or `{ kind: notModified }`
- `enterprise.publish { publication }`
- `enterprise.join { acceptance }` (the acceptance carries its `proof`), `enterprise.leave { organization }`
- `enterprise.person.bind { binding, email?, displayName }` (first sign-in) answers `{ kind: bound, person }`
- `enterprise.offer { subject, offerRevision }`, `enterprise.withdrawOffer { subject, offerRevision }`, where `subject` is a `ShareSubject`
- `enterprise.admin { session, expectedRevision, change }`: an enterprise admin's change, relayed by their own organization gateway with their session. There is no separate admin sign-in.
- Writes answer `{ kind: committed, revision }` or `{ kind: unchanged }`. Errors carry one code: a refusal below, `conflict`, `unknown_enterprise`, `busy` (retries ran out under contention), `unavailable` (the store could not write the change with its audit, so nothing was committed) or `malformed`.
- One owner, `nessa_enterprise::application::AuthorityCalls`, turns a call into an authority call for a `Caller` (an organization, or an admin acting on a named enterprise through their organization). A call acting for an organization goes to the enterprise that holds the caller, whatever organization the call names (Cedar then refuses a change to another organization there, in the caller's own audit): `unknown_enterprise` only when nothing holds the caller, `unavailable` when that cannot be read, and `unavailable` again when the holder found is gone before the change commits (retired or split between the two reads). `busy` when the authority's retries (`MAX_ATTEMPTS`) run out; `conflict` for an admin's stale `expectedRevision`, never retried. A view of another organization answers `forbidden` from Cedar (`org.own_link`, action `view`, checked against the record of the enterprise holding the caller), outside the audit log like every view. The view's time is read before any store read; the view is signed by the authority's `EnterpriseSigner`. Invite ids are minted at the authority. A join goes to the enterprise its acceptance names and an admin change to the enterprise in `Caller::Admin`; there `unknown_enterprise` means that enterprise does not exist. `Caller` is the only source of who calls: the admin's `session` on the wire is read only by the caller check, never by `AuthorityCalls`, and a call whose kind does not match the caller's is `malformed`. `AuthorityCalls` does not check a join's proof; the caller check does (E1).
- The decoder parses strictly, then checks every frame against this schema before it decodes, so a shape the schema refuses (a list where an object belongs, a bound passed) is `malformed` in Rust too. It alone also refuses an object that names a key twice, at any depth (JSON Schema cannot say this). The encoder checks each response it builds by decoding it back, so the authority never sends a frame its reader would refuse.
- Shape rules both readers hold: an optional request field is left out, never null; an optional field of a record (origin, policy, email, recovery) is always present and null when absent; no list holds the same item twice, and the decoder alone also refuses two items with one key (a team or organization twice, a person under two standings or listed twice in a join); every millisecond and counter is at most 2^53-1; bounds (keys 4, admins 64, bindings 16, members and needs 10000, teams 1000, names 64 characters, team names 80, origin 2048 bytes, error message 1024 characters) are owned by Rust constants: `scripts/enterprise-protocol/generate.py` writes the schema and vectors (a scripts test fails when the committed files differ from its output), and a Rust test lists each schema bound beside the constant that owns it and fails on any bound without an owner or with another value, and the vectors test one past each.

## 7. Product methods

| Method | Who | Change |
|---|---|---|
| `enterprise.status` | any member | new: id, name, your role, organizations you can see, view revision and age |
| `enterprise.orgs`, `enterprise.invite`, `enterprise.withdrawInvite`, `enterprise.removeOrg`, `enterprise.setPolicy`, `enterprise.setIdentity`, `enterprise.admins.set` | enterprise admin | new |
| `enterprise.leave` | organization admin (grant `credential.manage`, as `org.unlink`) | new (ENT-2c): records who asked, publishes, then records the leave; answers `{ state: leaving }`, or `enterprise_of_one`, `enterprise_refused { refusal }`, `enterprise_publication_too_large`, `enterprise_unavailable` |
| `org.policy.get` | any member | new (ENT-2c): `{ revision, rule, chosen }`; while none is chosen, `rule` is the enterprise's own policy from the held view (`EnterpriseRecord::policy_of` applies it to an organization that publishes none) |
| `org.policy.set { revision, rule? }` | organization admin (Cedar `org.policy.set`) | new (ENT-2c): the registry keeps the rule and who set it; `revision_conflict`, `org_policy_capacity`, `org_policy_unavailable`; the enterprise sees it at the next publication |
| `enterprise.join` | organization admin | new (ENT-2d) |
| `directory.search { query, after }` | any member | new; pages of 32 |
| `directory.teams { organization }` | any member | new |
| `visitor.statement { toward, windowKey }` | any member | new |
| `person.rename`, `person.remove`, `person.restore` | enterprise admin | moved up; same shapes |
| `person.suspend` | enterprise admin | new |
| `person.recoverAdmin { organization, person, atRevision }` | enterprise admin | new; a signed request the organization applies if no admin in its own registry now is Active in a view at or after `atRevision` (an enterprise revision: roles are the organization's, standing is the enterprise's, so no registry revision is carried; `PersonLifecycle` `RecoverOnNamedRev`); audited by both |
| `person.invite`, `person.invites`, `person.withdrawInvite`, `person.setRole`, `person.membership` | organization admin | stay |
| `share.candidates` | as today | answers across the enterprise, each row tagged with its organization |
| `share.grant` | as today | subject: a person (`PersonId`) or a team (`organizationId` + group) |

New refusals: `enterprise_not_joined`, `enterprise_view_too_old`,
`sibling_sharing_off`, `identity_source_mismatch`, `org_already_in_enterprise`,
`invite_spent`, `acceptance_stale`, `enterprise_last_admin`,
`org_has_admin` (for `person.recoverAdmin`). The authority's own refusals, as
built in E0b: `forbidden`, `enterprise_of_one`, `invite_unknown`,
`invite_expired`, `org_not_leaving`, `leave_not_due` (a finish before the leave's due time, ENT-1c), `person_unknown`, `person_removed`,
`person_id_taken`, `person_not_member` (recovery names someone who is not an
active member of that organization), `enterprise_id_taken`,
`org_keys_not_rotated`, `standing_relaxed` (a join while a listed person is
less restricted in the destination than in the enterprise of one, E2),
`revision_exhausted`.

## 8. Rules

The feature file rule IDs that check each rule are in brackets.

1. An organization is Joined in exactly one enterprise at every moment, except while Leaving. Joining needs an enterprise admin's invite and the organization admin's acceptance of that same invite; an acceptance is never reused; a finished leave makes an enterprise of one in the same commit. [ENTORG-001]
2. Every change commits against the revision its writer read; revisions never go down. [ENTORG-002]
3. An organization with people can join another enterprise only if every person resolves to the same enterprise person through a binding the new enterprise holds. Otherwise `identity_source_mismatch`. Ids are never remapped. [ENTORG-008]
4. An organization applies only a newer view under a pinned key; a quiet enterprise re-signs its current revision so the view stays fresh. [ENTORG-004]
5. Past the view's maximum age (default 10 minutes), the organization refuses all cross-organization work (admitting visitors, vouching, granting) and ends visitor sessions; its own members keep working, and an organization admin can always end a membership locally. [ENTORG-005]
6. Suspension and removal take effect at once at the enterprise; each organization ends that person's sessions and stops vouching when it applies the revision. This rule owns how long a removed person keeps access. Cross-organization access (visitor sessions, vouching, statements) always ends within the view's maximum age plus the statement lifetime, because past the maximum age rule 5 refuses it. Member sessions at the person's own organization end when that organization applies the revision: within the view's maximum age plus 5 minutes while it reaches the authority. An organization that cannot reach the authority keeps serving its members (rule 5) until it applies a newer view or an organization admin ends the membership locally; an enterprise outage never locks an organization out of its own work, so this access has no enterprise deadline. [ENTID-002, ENTID-006]
7. The last enterprise admin cannot be removed, suspended or demoted, checked at commit. In an enterprise of one, the enterprise admins are the organization's admins, derived, not stored. An organization with no active admin can be given one by an enterprise admin's signed request naming the revision it checks against; the organization applies it; audited. [ENTID-003]
8. A share from B to a person or team of A needs both Joined, B's sharing out On and A's sharing in On, at grant and at every access. B checks both in its own view; A also refuses to vouch. A rule turned Off refuses access while Off; it does not end the share. [XSHARE-001, VISIT-003]
9. When B applies a view where A is not Joined, shares to A's teams end, and shares to a person end unless the person is a member of B or of another Joined sibling with sharing in On at that moment. They are not restored later. [XSHARE-002]
10. Hiding an organization stops discovery only: no share ends and no access is refused. [ENTDIR-005, XSHARE-005]
11. A visitor's principal is qualified by its signer; a person share matches the enterprise person id only while B's view lists the person as an Active member of the signer. [VISIT-002, XSHARE-003]
12. A cross-organization share never moves work or cost: B pays for turns a visitor drives (B's leader sets `TeamTurnFacts` as for any turn), recorded under `org:<A>/<id>`. [XSHARE-004]
13. An enterprise of one behaves exactly as today; its enterprise admin is the organization admin. [ENTORG-009]
14. The four sign-in sources keep their meaning one level up: feed and listing sync at the enterprise; a roster invite binds an email to an enterprise person at first sign-in; a token claim still decides membership at the organization. [ENTID-008]
15. Today's guest link between a personal gateway and one organization is unchanged and stays a second source of trust; its `GuestSession` statement body is not changed. [VISIT-008]
16. B keeps the newest visitor statement per (signer, person) and drops older ones. [VISIT-001]

### State pages this supersedes when E3 lands

`auth-person-names` (an organization admin renames: becomes an enterprise
admin), `auth-membership-sources` (feed and listing write standing and role:
standing moves to the enterprise, role stays), `auth-directory-feed` (the feed
runs at the enterprise). E3 updates those pages in its pull request.

## 9. Out of scope

Enterprise billing and usage rollup, SCIM, links to organizations outside the
enterprise (contractors), moving an organization between enterprises with
different sign-in providers, phone screens, and a stolen enterprise signing
key (rotation races are not modelled).

## 10. Work streams

E0 is split in two pull requests: E0a (decision record, these contracts,
feature files, models; merged) and E0b (domain types, pure rules with their
property tests, wire schema and vectors, in-memory authority, phase-table rows
and `ENT-n:` titles, stress placeholders; done). The phase table
(`docs/design/logical-gateway/phases.json`) holds rows `ENT-0` to `ENT-8` (not
`E-n`, which the eval suite's engine phases already use); a pull request titled
`ENT-2:` (or `ENT-6a:`) is checked against its stream's lane. After E0b:

| Stream | Builds | After |
|---|---|---|
| E1 Authority | stores (memory, SQLite, Postgres), signer and rotation, person store, offers, `nessa enterprise serve`, embedded composition | E0b |
| E2 Organization link | join and leave, view cache, publication, organization rule, `SiblingTrust`, `enterprise.status`, `org.policy.*`; the two handoff rules below | E0b |
| E8 Stress harness | fixtures `enterprise`, `secondOrg`, chaos hooks | E0b |
| E6a Desktop mock | Settings › Enterprise, organization rule, people search, share dialog across organizations | E0b |
| E3 Identity lift | person facts out of the organization registry, standing split from role, `person.*` re-homed | E1, E2 |
| E4 Visitors and shares | PR 1 statement, admission, direct dial, offers; PR 2 share subjects, Cedar, candidates, ending rules | E2; merges after E3 |
| E5 Directory | `directory.*` | E2 |
| E6b Desktop build | the mocked screens | E6a approved |
| E7 Deploy | AWS: authority and shared user pool on the first stack; hosted composition | E1, E3 |

**Eval stand-in until E1.** E8 serves the in-memory authority over the
section 6 wire on loopback for the eval suite: binary `nessa-enterprise-eval`
(`crates/nessa-enterprise/src/bin/eval_authority.rs`, feature `eval`),
started by the `enterprise` fixture in `verification/eval/src/enterprise.ts`.
It stands in only for what E1 owns: the calling organization comes from the
`x-nessa-eval-actor` header instead of mutual TLS, and a missing or
unreadable header, or an admin `session` that is not a person id, fails
with HTTP 401; an
admin's `session` is read as their person id and acts on the one served
enterprise; join proofs are not checked; views are signed by a key the
stand-in makes at start and no real gateway pins, so no real gateway is
pointed at the stand-in; a frame that does not decode answers HTTP 400. The
step from a wire call to an authority call, including the `forbidden` answer
to a view of another organization, is `AuthorityCalls` (section 6), which
`serve` will call too. The organizations it founds
(`org-a`, `org-b`, ...), their acceptance keys and their publication counters
are the stand-in's and the fixture's, not the world's gateways; E2 replaces
them with the gateways' ids, keys and publications. Every answer carries an
`x-nessa-eval-boot` header naming the process run, so a restarted authority's
empty audit is never compared with answers from the run before.

Its eval-only control port pauses nothing itself (the world pauses the
process), makes the store answer `unavailable`, issues views dated older than
max age (it hands the feed an earlier time, so the not-modified choice uses
that time too; the holder's freshness check stays E2's), and lists each
enterprise's revision and audit outcomes with the refusal codes it knows,
read in whole passes until two passes agree on every revision. E1's pull
request that adds `nessa enterprise serve` points the fixture at it, deletes
the stand-in and keeps the hooks the stories use: the store fault becomes a
`faults.json` key read through `nessa-eval-control`, stale views follow the
world's clock, and the records come from an eval records surface of `serve`.

The two handoff rules found in the E0b review are held since E2 (PR
`ENT-2a:`), each with its model: a finished leave keeps everyone the
organization bound or handed over (`enterprise-leave-carry`, ENTORG-011),
and a join never undoes a standing decision (`enterprise-join-standing`,
ENTORG-012). Section 3 states both.

### Crate layout

`crates/nessa-enterprise` has three layers:

- **`domain`** holds the facts and the pure rules. Nothing there reads a clock, a store or the network: callers pass the time, the Cedar answer and where an organization is held, and get back a decision or a set of facts.
- **`application`** holds the ports and the `Authority`. The authority asks the policy about a change at the revision it read, then hands the change and that answer to the store, which refuses an answer given at any other revision.
- **`infrastructure`** holds the in-memory authority (store and feed under one lock, for tests and the embedded enterprise of one until E1's composition), the SQL store (`sql`, SQLite and Postgres, with its storage codec), the view signer on `nessa-secrets`' rotating signer (`AuthoritySigner::ephemeral` keeps its keyring in memory, for the embedded enterprise of one whose authority is in memory too: both start again with the gateway, so its view cache pins the fresh key) and the organization side check of signed views (`signer::receive`), the Cedar policy for who may make each change, and the wire codec.

```text
caller ──▶ Authority ──▶ EnterprisePolicyEvaluator (Cedar, at revision r)
               └──────▶ EnterpriseStore.apply(r, change, answer) ──▶ decide
change   ──▶ decide(record)  ──▶ record'          (authority, one write rule)
decision ──▶ AuditedRequest  ──▶ audit entries    (authority, kept with the write)
record   ──▶ view_for(org)   ──▶ view             (authority, what org sees)
view     ──▶ apply_view      ──▶ held view        (organization, newest only)
view     ──▶ visitor_facts / vouch_facts / share_path ──▶ facts for Cedar
```

## 11. Review

**Plan review (2026-12-06).** An independent adversarial review found five
blockers in the first draft: a plain person id as the visitor principal let a
sibling act for the resource organization's owners; hashed ids differ per
Cognito pool and do not exist on personal gateways; the Track G bridge does
not fit two hosted organizations; the Track G link was left undefined; a stale
view had no bound. All are fixed above. Structural cause: a person was treated
as one fact that three parties could assert; now the enterprise is the one
issuer of person ids, and rules 8 and 11 say which organization may vouch for
whom and at what view age.

**Authority review (2026-12-07).** Fifteen findings, all fixed above: access
decisions moved to Cedar (section 4); a new statement kind instead of changing
Track G's; role writes only in the organization; one owner for the sign-in
source; keys and address published by the organization; team members and team
offers; needs tied to live offers so a sibling cannot keep a Hidden
organization's rows; the member principal defined; freshness checked at grant
and vouch; newest statement kept.

**Models (2026-12-07).** Seven TLA+ models. They found
and this file now fixes: an acceptance carried over to a later join; a Left
organization in no enterprise; a quiet enterprise aging out; live visitor
sessions on an old view; A alone enforcing its sharing in; hiding ending
access because membership rows stopped; a need lost when it raced with hiding;
team members missing from needs; a single-step removal leaving an organization
with no admin, and a two-step removal stalling (now immediate removal plus
admin recovery at a named revision).

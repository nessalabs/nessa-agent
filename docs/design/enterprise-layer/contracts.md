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
| Sign-in source (issuer, client, membership source, directory sync cursor) | Enterprise authority. In an enterprise of one, the embedded authority takes it from the deployment's `NESSA_IDENTITY_*` settings, as today. A gateway of a served enterprise takes it only from its view and refuses to start with `NESSA_IDENTITY_*` settings that name another sign-in than that view | per deployment, `nessa-gateway/src/env/hosted_identity.rs` |
| Person id, bindings (issuer, client, subject), verified email, display name, standing (Active, Suspended, Removed) | Enterprise authority. It mints the id. A feed or listing sync writes only these, never a role | per org registry, `nessa-auth` `registry/external.rs`, `people.rs` |
| Membership of a person in an organization, and role (admin, member) | Organization registry, the only writer. The enterprise never writes a role: `person.recoverAdmin` is a signed request the organization applies itself | `Registry.memberships` (stays) |
| Teams and team closure | Organization registry | `registry/groups.rs` (stays) |
| Content, shares, credentials, keys, budgets, ledger, audit | Organization | unchanged |
| Organization rule: directory Listed or Hidden, sharing out On or Off, sharing in On or Off | Organization admin, in the organization's registry | `Registry.org_rules` and its transitions (ENT-2c) |
| What an organization publishes: members, admins, team names, members of teams it is asked for, rule, needs, keys, address | Organization, by its publication revision | does not exist |
| Publication kept per organization | Enterprise authority keeps the newest | does not exist |
| An organization's view (signed copy of enterprise facts for that organization) | Enterprise authority signs it; the organization's view cache holds it and decides from it | does not exist |
| Offer: "B shared something with person p, or with team t of A" | Resource organization B; the enterprise only carries it to the subject's organizations | `shareOffers.list` for one linked org |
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
PersonId            "pe_" + 26 base32: `PersonId::of(binding)`, SHA-256 of the binding with
                      which the person was first seen, under the tag `nessa-person-id/v1`.
                      Every gateway and authority derives the same id for the same sign-in.
                      Once a record holds a person, their id is read from it, never derived again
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
                      people: [{ person: PersonId, binding: Binding, standing: Standing }],
                      accepted_by: PersonId }
                    (`accepted_by` is the person who joined, one of `people` when they are
                    the enterprise's first admin; the frame's caller proof, section 6, is
                    the only proof. A person listed as Removed joins Suspended)
Admins              FirstToJoin | Named([PersonId]) | OfOrganization(OrganizationId):
                    a new served enterprise waits for the first join (`FirstToJoin`), which
                    makes its `accepted_by` the only named admin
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
AuthorityAddress    { origin: HttpOrigin, tls_root_sha256: [u8; 32] }: where a served
                    authority answers, and the SHA-256 of the SubjectPublicKeyInfo of the
                    root its serving chain ends at (ENT-1c-ii-b)
CallerProof         { channel, audience, organization, request, issued_at_ms, nonce,
                      intent? }: what one call to a served authority is good for (section 6,
                    "Caller proof"); `claim()` is the SHA-256 of its canonical bytes
InviteToken         { enterprise, enterprise_name, invite, organization_name, expires_at_ms,
                      issued_at_ms, authority: AuthorityAddress, view_key }: unsigned
                    (section 10, "Invite token"); `pins()` and `fingerprint()` (ENT-1c-iv)
InviteRef           first 16 bytes of SHA-256(`nessa-invite-ref/v1` ‖ invite id), Crockford
                    base32 (the invite id as its UTF-8 bytes, no length prefix): names an open invite in a view without carrying the invite id,
                    which is a bearer secret until used (ENT-1c-iv)
AuthorityAuditEntry { at_ms, initiator: Option<Operator>, event }: one per authority, not
                    per enterprise, since one keyring signs for every enterprise it serves.
                    event: RotationAsked { from } | KeyRotated { asked, epoch, rotation,
                    before, after } | RotationNotMade { asked, reason: Moved | Deposed |
                    Unavailable } | RotationFound { asked?, epoch?, rotation }. `asked` is
                    the ask's AuditNumber, which the store gives each entry (1, 2, ...).
                    `Operator` is the enterprise domain's copy of the deployment
                    `Initiator` (`application::operator_of`), since the domain may not
                    name an application type. `AuthorityHistory::restored` and `append`
                    refuse an impossible history: a settlement naming a missing or settled
                    ask, another operator or another `from`; an ask with no operator; a
                    `RotationFound` with an operator but no ask; a second rotation from a key
                    already audited (every key is fresh, so a key is rotated away once); a
                    `KeyRotated` whose keyring revision does not move forward.
                    `AuthorityHistory::reconcile(kept)` plans the settling entries, or refuses
                    when a kept rotation cannot be audited
                    (ENT-1c-viii-a)
```

`EnterpriseView` gains, signed with the rest of the view:
- `authority_tls_roots: [sha256]`, 1 or 2 entries: the root the authority serves
  under now, and the next one while a TLS root rotation is under way (section
  10). The organization's client accepts a server chain ending at any root the
  latest verified view names, and the invite token's root until the first view
  (ENT-1c-iv).
- `invites: [{ invite: InviteRef, organization_name, issued_by: PersonId,
  expires_at_ms }]`, the enterprise's open invites, so an enterprise admin's
  screen lists them (every member organization's gateway sees which names are
  invited; `enterprise.listInvites` answers only enterprise admins); never the invite id (ENT-1c-iv). On the wire,
  `AdminChange::WithdrawInvite` names the `InviteRef`; `AuthorityCalls` resolves
  it to the one open invite of the record with that ref and hands the domain's
  unchanged `Change::WithdrawInvite { invite }` to the authority. No open invite
  with that ref is `invite_unknown`.
- `admins: [PersonId]`, the enterprise admins, in every organization's view
  (E3). In an enterprise of one it is derived from the organization's admins, as
  rule 7 says, never stored.

E3 (identity lift) adds, and owns:
- `PersonRecord` keeps provider facts (`provider_listing: Awaited | Listed | Delisted`, `provider_role: Option<Admin | Member>`, `provider_email`, `provider_name`) separate from admin decisions (`admin_standing: Active | Suspended | Removed`, `admin_name`). The view carries `ViewPerson` with derived `standing` (`Removed` when `admin_standing == Removed`, `Suspended` when `admin_standing == Suspended || provider_listing != Listed`, else `Active`), derived `awaits_listing` (`admin_standing == Active && provider_listing == Awaited`), derived `display_name` (`admin_name.unwrap_or(provider_name)`), `email`, and `provider_role`. The enterprise never turns `provider_role` into an organization role: the organization's registry alone does, and only while its role source is the provider, which only an enterprise of one allows (rule 13 keeps a solo organization as today; a token claim is never written into `provider_role`). In a served enterprise roles are set by the organization's admins (`people.setRole`).
- `EnterpriseView` carries `carried: [PersonId]` (for a served enterprise, the organization's carried set, separate from `memberships`), `admins: [PersonId]` (derived from the organization's published admins in an enterprise of one), and `directory_caught_up: bool`. `view_for` lists every person in `record.people` for an enterprise of one, and includes `carried` people for a served enterprise (while directory search lists only people with at least one membership row in the view).
- The sign-in source's sync facts in the enterprise record (`DirectoryState { cursor, resynced_at_ms, caught_up }`), written only by authority changes `SyncPerson { binding, listed, provider_role?, email, display_name, cursor, minted }`, `Resync { listed, cursor, taken_at_ms }`, and `SetDirectoryCaughtUp { caught_up }` with `Actor::Authority`. A feed or listing writes provider listing, name, email and `provider_role`, never admin standing, admin name, or an organization role, and is never refused by the last-admin rule.
- The embedded enterprise of one made durable (plan D9), as ENT-3's first pull request: the gateway's own SQL store (`SqlEnterpriseStore`), `AuthoritySigner::ensure` on the gateway's secrets and the pinned keys in the link store, so person ids (and from E3 principal ids) survive a restart. It replaces "embedded composition" in E1's plan line.
- `SetOwnIdentity { identity }`, actor `Authority`, accepted only in an enterprise of one: a durable enterprise of one applies it at start when the deployment's `NESSA_IDENTITY_*` settings differ from its stored sign-in source (model `OfOneRestart`, SourceFollowsSettings). `SetIdentity` stays meaningless in an enterprise of one.
- A bind answers the revision the binding stands at: `OrgBindAnswer::Bound { person, revision }`, wire `{ kind: bound, person, revision }`. For sources without a follower (`tokenClaim`, `roster`), a bind updates the existing person's `provider_email` and `provider_name` from the token. The organization admits a first sign-in only from a held view at or after that revision, so a person the directory already removed never signs in on an older view (model `identity-lift#AdmitOnlyListedActive`).
- The authority answers a bind `busy` or `unavailable` until its directory follower has caught up since it took over (`sign-in-catch-up#NoBindForGonePair`), today's `caught_up` gate one level up.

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

- `decide(record, expected_revision, change, facts) -> Committed { record', retire, create } | Unchanged | Conflict | Refused(reason)`. `facts` carries the actor, the Cedar answer with the revision it was checked at, the time, and who holds an organization now (the store answers that inside the same transaction: alone in its enterprise of one, with each person that enterprise holds and their standing there; held by a served enterprise; or unknown). Order: conflict (expected is not the record's revision, or the Cedar answer was checked at another revision), forbidden (Cedar said no), then per change: enterprise of one (invite, withdraw invite, leave, remove organization, set the default rule, set the sign-in source, set admins and recover an admin have no meaning there; renaming, suspending, restoring and removing a person do), organization not free, invite unknown, spent or expired, acceptance stale, identity source mismatch, a standing the join would relax (`standing_relaxed`), a founding join whose `accepted_by` is not a listed person with Active standing (acceptance stale again), not joined or not leaving, person unknown or removed, enterprise id taken, last enterprise admin, `Unchanged` when the change would write nothing (a publication no newer than the kept one included, unless it is as new and names another address), organization keys not rotated (a publication whose keys differ from the organization's row: keys change only through a signed rotation, E2), and only then `revision_exhausted` past 2^53-1, else committed with the next revision. The commit holds every write, so a store only persists it: `retire` is the enterprise of one a joining organization leaves; `create` is the enterprise of one a finished leave makes. That new enterprise of one has the organization's name, the old enterprise's sign-in source, the organization's last publication (with no needs) and the unchanged records of every person the organization carries (its carried set: everyone it bound in this enterprise, everyone its join listed, and every member of the publication it held when it started leaving or was removed), so person ids are never remapped (from that commit on, each enterprise is the one writer of its own copy of those records: the copies are deliberate, and a later rejoin needs them to resolve to the same person again); the leaving organization's publication, recovery, its offers and offers to its teams leave the old record in the same commit, and the other organizations' needs are trimmed to the offers left. A join is an identity source mismatch unless every person the acceptance lists carries a distinct binding held by the enterprise's current sign-in source that either resolves to the same person id or is new with an unused person id (adopted in the same commit without relaxing any standing held in the retiring enterprise of one), and the acceptance lists every person the retiring enterprise of one holds; it is `standing_relaxed` while any of those people is less restricted here than in the enterprise of one (Active, then Suspended, then Removed; the standing is the enterprise of one's when the store holds it, else the one the acceptance brings), so a suspension or removal made after the acceptance is never undone. A bind by an organization in a served enterprise adds the person to its carried set (an existing person not yet carried by it commits only that; an enterprise of one keeps no carried set); Cedar `org.bind` decides which organizations may bind (Joined or Leaving). A join sets the carried set to the people it listed. A leave or removal adds the kept publication's members in the same commit. Nothing else changes the carried set, so a member dropped before the last publication, or a person another organization bound, is not carried. A Leaving organization cannot publish (`enterprise_not_joined`). An organization's link publishes its current membership before it asks to leave (E2). An acceptance is void once its invite is used, withdrawn or expired, or once it no longer names the organization's current enterprise. An organization that leaves or is removed goes through Leaving, and becomes an enterprise of one in the commit that finishes the leave.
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
| Organization rule | organization policies | `organization.manage` | membership role |

Today about 70 permits require `principal.organization ==
resource.organization` (`shares.cedar`, `ownership.cedar`, `profiles.cedar`,
`readers.cedar`, `sandboxes.cedar`, `nessa-issues` policies). They stay: a
visitor's session carries the resource organization as its organization, as
Track G does today, and the new cross-organization permits add the
`context.crossOrg` conditions on top. E4 lists each permit it widens.

## 5. Ports

| Port | Side | Calls | Answers |
|---|---|---|---|
| `EnterpriseStore` | authority | `found(record, actor, now)`, `read(enterprise)`, `holder_of(org)`, `apply(enterprise, expected_revision, change, facts)`, and from ENT-1c-vii `leaving()`, each Leaving row's `(enterprise, organization, leave_due_at_ms)` as the record holds it, for the finisher to rebuild its queue from; reads answer `StoreUnavailable` when the store cannot be read, so a store that is down is never reported as an unknown enterprise; a publication is the change `Publish`. It persists the commit `decide` returns (record, retired and created enterprise of one) in one transaction, and refuses a created id that is taken (`enterprise_id_taken`); `found` creates an enterprise with the domain's `found` check and answers `Committed(revision)`, `Refused(enterprise_id_taken | org_already_in_enterprise)` or `Unavailable`. Every store runs the same steps, `application::transaction` (`apply_in`, `found_in`, `holder_of_in`, `view_in`), over its own `StoreTransaction`: it reads, decides, picks the audit entries and settles the answer once, and a store only says how to read records, whether an id was used, and how to write a commit. Which enterprise holds an organization is the pure rule `holder_among(org, records)` over the records that name it, sorted by id. A retire names the revision the decision read, and the store refuses it if the record moved. Every founding, commit and refusal appends its `AuditEntry` values in the same transaction, so no change is reported without its evidence and a failed audit write fails the commit (`Unchanged` and `Conflict` change no record, version or entry): a join also appends `RetiredInto` to the retired enterprise of one, and a finished leave appends `SplitFrom` to the enterprise of one it makes, both naming the same request. `audit(enterprise)` reads them back, and `record_at(enterprise, revision)` returns the record as it stood at any revision an entry names, so each entry's `before` and resulting revisions show what changed. A store that cannot write a change together with its entries answers `Unavailable` and commits nothing; the authority reports it (`unavailable` on the wire) and never reports success. The in-memory store writes both under one lock and cannot fail that way, and it keeps nothing past the process: durability is the SQL store (`infrastructure::sql`, SQLite or Postgres through `nessa-data`), which takes the store's one write row first, checks the fence, reads what `decide` needs (the record and every record that names an organization the change asks about) and writes the record, its version, the retired and created enterprises, the organization index and the entries in that same transaction (model `AuthorityStoreWrite`). Records and audit entries are stored as one JSON body each by `infrastructure::sql::codec`, which reuses the wire's value shapes. An enterprise id is never used twice: an id that ever held a record or an entry is taken (`enterprise_id_taken`), so a retired enterprise keeps its log alone | `Committed(revision)`, `Unchanged`, `Conflict`, `Refused(reason)`, `UnknownEnterprise`, `Unavailable` |
| `EnterpriseFeed` | authority | `view(org, after: { enterprise, revision, issued_at_ms }?, now)`; `watch(org)` comes after E1, which polls (the link refreshes at a quarter of the view's maximum age, and a caller proof made per request does not cover a long-lived stream; its own issue is opened first) | `View`, `NotModified` (only when `after` names the organization's current enterprise and its current revision, and was issued less than half the maximum age ago, so a quiet enterprise re-signs before a view ages out: `not_modified` in `view.rs`), `NotHeld`, `Unavailable` (the store could not be read) |
| `EnterprisePolicyEvaluator` | authority | `evaluate(actor, change, record)` | allow or refuse, from Cedar |
| `EnterpriseIdSource` | authority | `enterprise_id()`, `invite_id()` | a fresh id |
| `EnterpriseSigner` | authority | `sign(view)`, `current_key()`; signs the canonical bytes of the view (schema `Signing`, checked against the known Ed25519 answer in the vectors; a signed view is sent exactly as its canonical bytes, every list in the order the encoder writes it, and `decode_response` refuses a view that would decode to other bytes than were sent) under `SigningDomain` `nessa-enterprise-view/v1`, rotations over the canonical bytes of `{ from, to }` under `nessa-enterprise-rotation/v1`. `AuthoritySigner` sits on `nessa_secrets::RotatingSigner`, made with a fixed `RotationPolicy` (that domain, that body, `MAX_KEPT_ROTATIONS` kept): the private key and the kept rotations in one reserved deployment secret (`rotating-signer`, which no caller of the secret store can read, write or remove and a verify-only KMS grant cannot decrypt), written by compare-and-set under the deployment fence and opened again only when its revision moves. Rotation is not on the port: `AuthoritySigner::rotate(epoch, from)` answers no rotation when the keyring no longer holds `from` or moved before the write, and otherwise `KeyRotated { epoch, rotation, before, after }` (the keyring revisions), which `nessa enterprise rotate-key` (E1c) records with its initiator in the authority's audit | `SignedView { view, signature, rotations }`; `SignerFault::Unavailable` (the store or key service did not answer, or the leader was deposed) or `SignerFault::Damaged` (the keyring is missing or does not open) |
| `ViewCache` | organization | `held()`, `offer(signed view)` (through the `SignedViewCheck` port, whose `Ed25519ViewCheck` adapter is `signer::receive`, keeping the pinned keys it answers) | `Applied`, `Dropped(reason)` |
| `PersonDirectory` | organization | `resolve(binding)`, `person(id)`, `search(query, after)`, `teams(org)` | reads the held view only; `teams` of the organization's own reads its registry for who is in each team (ENT-5: `directory_page`, `directory_teams` and `EnterpriseLink::own_teams`) |
| `SiblingTrust` | organization | `vouches(signer, person, now)` | `Keys(..)`, `NotSibling`, `NotMember`, `ViewTooOld` |
| `AuthorityFeed` | organization (port in `nessa_enterprise::application::ports` from ENT-1c-v; the gateway uses it with no alias) | `view(org, after?)`: the gateway's side of `EnterpriseFeed`, signed | `View(signed)`, `NotModified`, `NotHeld`, `Unreachable` |
| `AuthorityApply` | organization (same move) | `apply(org, change)` with the organization as actor (`Publish`, `Leave`), `bind(org, binding, email?, displayName)` | `ApplyAnswer`: `Committed`, `Unchanged`, `Refused(reason)`, `Busy` (contention outlasted the retries), `Unreachable` (store or transport down); `bind` answers `OrgBindAnswer` (today's gateway `BindAnswer`, renamed in the move): `Bound(person)` in place of `Committed`/`Unchanged` |
| `JoinTarget` | organization (same file, ENT-1c-v) | `join(acceptance)`: the caller hands over the acceptance only; the implementation signs the caller proof with the organization's own statement signer | `JoinAnswer`: `Joined { enterprise, revision }`, `Refused(reason)`, `Busy`, `Unreachable` |
| `CallerCheck` | authority (ENT-1c-iii) | `check(observed_channel, frame, now)`: section 6's check in its order, with the audience (`AuthorityAddress.origin`) given at construction and the nonce seen set inside the adapter, one per term | `Caller`, or `CallerRefused` (`unauthenticated` or `session_invalid` on the wire; `unavailable` when the store or session verifier cannot be reached) |
| `AuthorityAudit` | authority (ENT-1c-viii) | `append(Vec<AuthorityAppend>)` (all or none in one fenced write; the store stamps the time under its write row and gives the numbers, so a reconcile plan lands whole), `read() -> AuthorityHistory`, over the same fenced store as enterprise writes (SQL table `authority_audit`) | `Appended(numbers)`; `Refused(impossible)` (nothing written); `Deposed` when the store's fence moved past the writer's epoch, so a replica or one-shot that lost the lease appends nothing (SQL only: the in-memory store has no fence); `Unavailable` |
| `OrganizationRegistry` | organization (`nessa-auth`) | `snapshot(org)`: registry revision, active people (admin or not, external subject, name), active teams with their closure members, rule; `set_rule(org, initiator, base revision, rule?)`, `note_leave(org, initiator, at)` and `settle_leave(org, noted revision, outcome)` (who asked to leave and what came of it: leaving, refused with its code, or unanswered) | a snapshot, or the new revision; `NotMember`, `RevisionConflict { revision }`, `Capacity`, `Unavailable` |

The embedded authority (enterprise of one) implements the authority ports in
the gateway process and has no wire.

One mapping from an authority answer to an organization's answer. The wire's
`Answer` (`nessa_enterprise::application::Answer`) is turned into
`ApplyAnswer`, `OrgBindAnswer`, `FeedAnswer` and `JoinAnswer` by one set of
functions in `nessa_enterprise::application` (ENT-1c-v), which the served
client, the in-process adapters and the admin relay (ENT-2d) all call; `InProcessApply` and
`InProcessFeed` become thin adapters over `AuthorityCalls::answer` with
`Caller::Organization`, and keep no holder lookup, store-answer mapping or
signing of their own. The mapping:

| Authority answer | Apply / bind | Feed | Join | Admin relay (product answer) |
|---|---|---|---|---|
| `committed` | `Committed` | | `Joined { enterprise, revision }` | `{ revision }` |
| `unchanged` | `Unchanged` | | | `{ revision }` (the current one) |
| `invited` | | | | `{ revision, invite, token, fingerprint, expiresAtMs }` |
| `bound` | `Bound(person)` | | | |
| `view` / `notModified` | | `View(signed)` / `NotModified` | | |
| a refusal code, `not_allowed` included | `Refused(refusal)` | `Unreachable`, logged with the code (the held view then ages out under rule 5; it is never read as the organization being let go) | `Refused(refusal)` | `enterprise_refused { refusal }` |
| `unauthenticated` | `Refused(NotPermitted)`, logged with the code | `Unreachable`, logged | `Refused(NotPermitted)` | `unavailable`, logged (the gateway's own proof failed; signing in again would not help) |
| `session_invalid` | | | | `enterprise_sign_in_required` |
| `conflict` | `Busy` | | | `revision_moved` (prepare again, which needs a new token) |
| `unknown_enterprise` | `Refused(NotJoined)` | `NotHeld` | `Refused(AcceptanceStale)` (the invite's enterprise is not served there) | `unavailable` |
| `busy` | `Busy` | `Unreachable` | `Busy` | `unavailable` |
| `unavailable`, `malformed`, any transport fault (connect, TLS, timeout, a non-200 answer, a frame that does not decode), and any answer of the wrong kind for the call | `Unreachable` | `Unreachable` | `Unreachable` | `unavailable` |

`AuthorityCalls` answers `unknown_enterprise` only when nothing holds the
caller, and `unavailable` when the holder is gone after lookup, so the table
gives the in-process and served adapters the same answer for the same store
answer. No client retries: retries are owned once, by the authority. A join
whose answer was lost and is sent again answers `Refused(OrganizationNotFree)`;
the port reports it as it is and the caller settles it by its next view.

The organization's link (`nessa-enterprise` `link::application::EnterpriseLink`,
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
bind adds the person to its carried set). Before anything else `enterprise.leave` records in the registry who asked and when (`Registry.enterprise_leave_requests`, newest 512 kept), since the enterprise's own audit names only the organization, and once answered records the outcome on that same request; when that record fails (including when 512 newer requests trimmed the request away first, which `settle_leave` answers `Capacity`) the call answers `unavailable` even if the leave committed (the view still says Leaving), and asking again records a new request with its outcome. It then holds the
registry fence from the snapshot through the publication's commit until the
leave is answered (at most 4 s, waiting for a pass already running included, under the registry's 5 s write wait so a waiting registry write still lands; then the link reads its state again and answers `leaving` or `unavailable`), and sends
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

**Durable enterprise of one and link store (ENT-3a, ENTID-011).** An embedded
enterprise of one keeps its record and audit in `enterprise-of-one.sqlite3`
(`SqlEnterpriseStore`), its signing keyring in `secrets.sqlite3`
(`AuthoritySigner::ensure`), and the organization's pinned keys, pinned
enterprise, TLS root and last signed view in `enterprise-link.sqlite3`
(`SqlLinkStore`, re-verified on load); all three live in the leader's
`SQL_STORES` set so they move together on leader change or restore. At startup
the gateway refuses, naming the out-of-step store pair and recovery advice, when
the link store's pinned enterprise differs from the record (or the record is
missing while a link state exists), when the link store's re-verified last view
is newer than the record's revision, or when the keyring's current key is not
pinned or reachable via kept rotations (`PinnedKeys::reaches`). When the link
store alone is missing on an enterprise of one, the gateway re-pins its own key
and enterprise; when deployment sign-in settings differ from the stored record,
the authority applies `Change::SetOwnIdentity` (enterprise of one only). Local
`nessa auth init` founds the enterprise of one under the leader lease and binds
the constant owner pair `(nessa-local:<gateway>, owner, owner)`. Model:
[`OfOneRestart`](../../state/services/enterprise/of-one-restart.md).

## 6. Wire between an organization gateway and a served authority

New schema `protocol/enterprise/v1.json`, with vectors. The caller is an
organization gateway over mutual TLS with its workload identity, and every call
carries a caller proof signed by an organization key (below, "Caller proof").

As built in E0b (`nessa-enterprise::infrastructure::wire`, schema and vectors
agree with the Rust decoder; a case the schema cannot express is named so in
the vectors):

- `enterprise.view { organization, after?: { enterprise, revision, issuedAtMs } }` answers `{ kind: view, view, signature, rotations: [{ from, to, signature }] }` (at most `MAX_KEPT_ROTATIONS` rotations, oldest first, one unbroken chain to the signing key) or `{ kind: notModified }`
- `enterprise.publish { publication }`
- `enterprise.join { acceptance }` (until ENT-1c-iii the acceptance carries its own `proof`; from then the frame's caller proof is the only one), `enterprise.leave { organization }`
- `enterprise.person.bind { binding, email?, displayName }` (first sign-in) answers `{ kind: bound, person, revision }`
- `enterprise.offer { subject, offerRevision }`, `enterprise.withdrawOffer { subject, offerRevision }`, where `subject` is a `ShareSubject`
- `enterprise.admin { session, expectedRevision, change }`: an enterprise admin's change, relayed by their own organization gateway with their session. There is no separate admin sign-in. From ENT-1c-iii `session` is a fresh ID token from the enterprise's sign-in source whose `nonce` is `base64url(admin_intent(enterprise, audience, change, expectedRevision))` (below). `change: invite` answers `{ kind: invited, revision, invite: InviteRef, token }` (the invite id travels only inside `token`), the invite token of section 10 (ENT-1c-iv); `change: withdrawInvite` names an `InviteRef`.
- From ENT-1c-iii every request frame carries `proof: { statement, nonce }` beside `id`, `method` and `params`, `join` included. Bounds, each owned by a Rust constant: `session` 8 KiB (`MAX_SESSION_BYTES`, sized for an ID token), `statement` 16 KiB (nessa-auth's), `nonce` 16 bytes.
- Writes answer `{ kind: committed, revision }` or `{ kind: unchanged }`. Errors carry one code: a refusal below, `conflict`, `unknown_enterprise`, `busy` (retries ran out under contention), `unavailable` (the store could not write the change with its audit, so nothing was committed), `malformed`, or from ENT-1c-iii `unauthenticated` (the proof or statement is missing, bad, expired or replayed, or was made for another channel, authority or request) and `session_invalid` (an admin's ID token is missing, bad, expired, from another sign-in source, made for another change, or names a person who is not an Active member of the relaying organization). Neither is `not_allowed`: `not_allowed` is a proven caller that Cedar refused.
- One owner, `nessa_enterprise::application::AuthorityCalls`, turns a call into an authority call for a `Caller` (an organization, or an admin acting on a named enterprise through their organization). A call acting for an organization goes to the enterprise that holds the caller, whatever organization the call names (Cedar then refuses a change to another organization there, in the caller's own audit): `unknown_enterprise` only when nothing holds the caller, `unavailable` when that cannot be read, and `unavailable` again when the holder found is gone before the change commits (retired or split between the two reads). `busy` when the authority's retries (`MAX_ATTEMPTS`) run out; `conflict` for an admin's stale `expectedRevision`, never retried. A view of another organization answers `not_allowed` from Cedar (`org.own_link`, action `view`, checked against the record of the enterprise holding the caller), outside the audit log like every view. The view's time is read before any store read; the view is signed by the authority's `EnterpriseSigner`. Invite ids are minted at the authority. A join goes to the enterprise its acceptance names and an admin change to the enterprise in `Caller::Admin`; there `unknown_enterprise` means that enterprise does not exist. `Caller` is the only source of who calls: the admin's `session` on the wire is read only by the caller check, never by `AuthorityCalls`, and a call whose kind does not match the caller's is `malformed`. `AuthorityCalls` does not check a proof; `CallerCheck` does, before it (below). From ENT-1c-iv `AuthorityCalls` takes the authority's `AuthorityAddress` at construction and builds the invite token from it.
- The decoder parses strictly, then checks every frame against this schema before it decodes, so a shape the schema refuses (a list where an object belongs, a bound passed) is `malformed` in Rust too. It alone also refuses an object that names a key twice, at any depth (JSON Schema cannot say this). The encoder checks each response it builds by decoding it back, so the authority never sends a frame its reader would refuse.
- Shape rules both readers hold: an optional request field is left out, never null; an optional field of a record (origin, policy, email, recovery) is always present and null when absent, except the marker `awaitsListing`, which is only ever `true` and is left out otherwise; no list holds the same item twice, and the decoder alone also refuses two items with one key (a team or organization twice, a person under two standings or listed twice in a join); every millisecond and counter is at most 2^53-1; bounds (keys 4, admins 64, bindings 16, members and needs 10000, teams 1000, names 64 characters, team names 80, origin 2048 bytes, error message 1024 characters) are owned by Rust constants: `scripts/enterprise-protocol/generate.py` writes the schema and vectors (a scripts test fails when the committed files differ from its output), and a Rust test lists each schema bound beside the constant that owns it and fails on any bound without an owner or with another value, and the vectors test one past each.

### Caller proof (ENT-1c-ii-b, checked from ENT-1c-iii)

How the served authority knows who calls. One signed claim binds every fact
the authority acts on, and the authority rebuilds the claim from what it
observed itself, so a proof is good only for the exact connection, authority,
organization, request and admin change it was made for.

`CallerProof` (`nessa_enterprise::domain::caller_proof`):

| Field | Value | Taken at the check from |
|---|---|---|
| `channel` | SHA-256 of the SubjectPublicKeyInfo of the client leaf certificate on this TLS connection | the verified peer chain of the connection the frame came on |
| `audience` | the authority's `HttpOrigin` (`AuthorityAddress.origin`, also in the invite token) | serve's own `NESSA_ENTERPRISE_PUBLIC_ORIGIN` |
| `organization` | the organization that acts (for a join, the joining organization) | the statement envelope |
| `request` | SHA-256 of the canonical bytes of `{ id, method, params }`, the frame without `proof` | the decoded frame |
| `issuedAtMs` | the statement's issue time | the statement envelope |
| `nonce` | 16 random bytes, new per call | the frame's `proof.nonce` |
| `intent` | `enterprise.admin` only: `admin_intent(enterprise, audience, change, expectedRevision)` = SHA-256 of the canonical bytes of `{ tag: nessa-enterprise-admin-intent/v1, enterprise, audience, change }` followed by `expectedRevision` as 8 bytes big-endian, so a token is good for one change, at one revision, in one enterprise, at one authority; `null` in the canonical bytes otherwise | the decoded `admin` params |

`caller_proof_bytes` is the view's canonical encoding of the fields with the
domain tag `nessa-enterprise-caller/v1` as a `tag` field and the digests and
nonce in base64url without padding; `claim` is its SHA-256. Both, and `admin_intent`, live in
`nessa_enterprise::infrastructure::caller_proof` (the canonical encoder and
the hash are infrastructure; the domain holds `CallerProof`, `Observed` and
`AuthorityAddress`). `admin_intent` is the one owner of the intent hash, used by serve's check and by
the relaying gateway when it asks for the admin's ID token. The generator's
vectors hold the canonical bytes and claims (each field changed alone, intent
present and absent), checked in Rust and Node.

Carrier: the organization signs the claim through its existing statement
envelope, `StatementKind::EnterpriseCall { claim: [u8; 32] }` in nessa-auth,
which lives at most `MAX_CALL_LIFE_MS` (60 s) and knows nothing of the fields
behind the 32 bytes. Organization and issue time are read from the envelope,
not repeated in the frame. The acceptance is part of a join's `params`, so the
request hash covers it: a join has no separate proof.

`CallerCheck` runs one order:

1. **Channel.** Serve accepts any client certificate; the handshake proves the
   caller holds its key, and no client certificate means no handshake. A gateway
   makes a new self-signed one for each connection. It names nobody: serve takes
   the leaf's SPKI hash, which the claim binds the call to.
2. **Envelope.** The statement opens, is of kind `EnterpriseCall`, is current,
   and `until - issued <= MAX_CALL_LIFE_MS`.
3. **Key.** The signer is in the key set the store holds for the acting
   organization: for any call but `join`, the `OrgRow.keys` of the record that
   holds it, in state Joined or Leaving; for `join`, the `OrgRow.keys` of the
   enterprise of one that holds `acceptance.organization`, which must be
   `acceptance.current_enterprise`. Never `acceptance.keys`: those are what the
   join installs. An organization the store does not hold may only `join`: the
   record of `acceptance.enterprise` must have `acceptance.invite`, in any state,
   and the signer must be one of `acceptance.keys`, since the store has no other
   key for it. A used, withdrawn or expired
   invite is then refused with its own reason once the proof passes, before
   the join is decided or audited.
   No such invite, no holder for another call, or a holder of the wrong kind is
   `unauthenticated` and writes nothing; a store that cannot be read is
   `unavailable`.
4. **Claim.** The statement's claim equals `claim(&CallerProof::expected(
   observed, organization, issued_at_ms, nonce))`, with organization and issue
   time from the envelope; this compares channel, audience, request, nonce and
   intent.
5. **Nonce.** `(organization, nonce)` was not accepted before in this replica's
   term. The seen set is in memory and drops an entry at `until` plus the clock
   skew. A new leader starts empty: within the 60 s life a replay to it can come
   only over the same channel (step 4). The stores keep it from writing twice,
   which the model assumes: a repeated publish, bind, offer or leave answers
   Unchanged, an admin change carries its expected revision, and a join finds
   its organization already taken (`OrganizationNotFree`).
6. **Admin session.** For `enterprise.admin`, the ID token verifies against the
   holding record's `IdentitySource` (signature by its JWKS, `exp`, `iat` within
   10 minutes) with `nonce == base64url(intent)`, and the person is resolved by
   `Binding { issuer, client, sub }` in that record and must be an Active
   member of the organization that signed the proof (`via`), so a token one
   gateway relayed cannot be relayed by another. Any failure here is
   `session_invalid`, or `unavailable` when the verifier cannot be reached.

The result is `Caller::Organization(org)` or `Caller::Admin { person, via,
enterprise }`. Whether that caller may act stays in Cedar. An invite is all
a joining organization needs: nobody registers it, its keys or its certificates
first. Whoever holds an invite can join as any organization the store does not
hold, so an invite is a secret until it is used, and it can never take over an
organization the store holds. Model
`CallerProof` (`docs/state/services/enterprise/caller-proof.md`): ChannelBound,
OrganizationBound (stated over what the organization sent: audience, key, join
key and claim comparison each have a control that breaks it),
AdminIntentBound, AdminRelayedByOwnOrg, NewcomerInvited, NewcomerKeysProven and
OnceWithinTerm.

## 7. Product methods

| Method | Who | Change |
|---|---|---|
| `enterprise.get` | any member | new: id, name, your role, organizations you can see (at most 1000, `complete` false past that; there is no separate `enterprise.orgs`), view revision and age. `role` in a served enterprise comes from the held view's `admins` (`enterprise.listAdmins` lists them), and in an enterprise of one from the organization's registry |
| `enterprise.createInvite { organizationName, expiresAtMs }` + admin fields | enterprise admin | new (ENT-2d relay): `{ revision, invite: InviteRef, token, fingerprint, expiresAtMs }`; `token` is the section 10 invite token, a secret to hand over; `fingerprint` is `InviteToken::fingerprint()`, computed by the gateway, never re-derived by a client |
| `enterprise.listInvites` | enterprise admin | new (ENT-1c-iv puts them in the view): `{ invites: [{ invite: InviteRef, organizationName, issuedBy: { person, name }, expiresAtMs }] }`, from the held view |
| `enterprise.revokeInvite { invite: InviteRef }`, `enterprise.removeOrganization { organization }`, `enterprise.setPolicy { policy }`, `enterprise.setIdentity { identity }`, `enterprise.setAdmins { admins: [PersonId] }`, each + admin fields | enterprise admin | new: `{ revision }` |
| `enterprise.listAdmins` | any member, not a paired device | new (ENT-6c): `{ items: [{ person, name, organization: { organization, name } }] }`, the held view's `admins` sorted by name; `organization` is the first one the view names them in, the caller's own before others; `name` and `organization` are null, and the row last, for an admin the view does not name (their organization is hidden) |
| `enterprise.prepareChange { method, params }` | enterprise admin | new (ENT-2d relay): `{ revision, nonce, issuer, clientId }` for a served enterprise, so the client asks the enterprise's sign-in source for an ID token with that `nonce` (`base64url(admin_intent)`, the intent of the change the gateway builds from exactly that method and params); `{ revision, nonce: null }` in an enterprise of one, whose admin changes the organization admin makes with no token |
| `enterprise.leave` | organization admin (grant `organization.manage`, as `organization.unlink`) | new (ENT-2c): records who asked, publishes, then records the leave; answers `{ state: leaving }`, or `enterprise_of_one`, `enterprise_refused { refusal }`, `enterprise_publication_too_large`, `unavailable` |
| `organization.getPolicy` | any member | new (ENT-2c): `{ revision, rule, chosen }`; while none is chosen, `rule` is the enterprise's own policy from the held view (`EnterpriseRecord::policy_of` applies it to an organization that publishes none) |
| `organization.setPolicy { revision, rule? }` | organization admin (Cedar `organization.manage`) | new (ENT-2c): the registry keeps the rule and who set it; `revision_moved`, `organization_policy_limit_reached`, `unavailable`; the enterprise sees it at the next publication |
| `enterprise.getInvite { token }` | organization admin | new (ENT-2d): reads the token only, no network: `{ enterprise, enterpriseName, organizationName, expiresAtMs, authorityOrigin, fingerprint }`, or `invite_token_invalid` |
| `enterprise.getWaitingInvite` | organization admin | new (ENT-7): `{ token }`, the invite the gateway's host keeps for this organization (`NESSA_ENTERPRISE_INVITE_FILE`), or null when none is there or it can no longer be used (ENTORG-035) |
| `enterprise.renewLink { token }` | organization admin (grant `organization.manage`) | new (ENT-2d): for an organization already in the token's enterprise that missed a TLS root rotation: pins the token's root and view key again and changes no membership; `{ revision }` from the first view under the new pins, or `invite_token_invalid`, `unavailable` |
| `enterprise.join { token }` | organization admin (grant `organization.manage`) | new (ENT-2d): the gateway builds the acceptance from its registry and calls `JoinTarget`; `{ state: joined, enterprise, revision }`, or `enterprise_refused { refusal }`, `invite_token_invalid`, `unavailable` (`Busy` or `Unreachable`) |
| `enterprise.searchPeople { query, after? }` | any member, not a paired device | new (ENT-5): `{ people: [{ person, name, email, standing, organizations: [{ organization, name }] }], after }`, read from the held view only, so only people it may send (section 3); finds by name or verified email, case and surrounding spaces ignored; never a Removed person; sorted by name, then person id; at most 32 rows, fewer when the next would not fit one frame; `organizations` are the caller's own first, then Joined Listed ones (`EnterpriseView::names`, the same rule `view_for` names teams by), at most 32, never a Hidden one; `email` null when the view holds none; `after` an opaque keyset cursor (the revision of the view the search's first page was read from, kept by every later cursor of that search, then name, person id), null on the last page, and the next page starts strictly after it in the view held then (model `DirectoryPaging`); `page_expired` when the held view is older than that revision or a person the query matches changed after it (model `DirectoryRenames`) (a rename moves their key; person records carry the revision that last changed them), and the client starts again; `directory_view_too_old` while the held view is past its maximum age |
| `enterprise.listTeams { organization }` | any member, not a paired device | new (ENT-5): `{ teams: [{ group, name, members }], complete }`, sorted by name, cut to one frame with `complete` false; the caller's own organization's teams from its registry (their owner), each member by the person id the held view lists, one not yet bound left out; another organization's teams only while the held view names them (Joined and Listed), `members` null unless the caller's organization shares with the team; `directory_view_too_old` while the held view is past its maximum age |
| `visitors.attest { toward, windowKey }` | any member | new: `{ statement, untilMs, origin, serverNowMs }`; `origin` is the address `toward` publishes, which the window dials and signs |
| `visitors.listOffers` | any member | new: `{ items: [{ organization: { organization, name }, subject, offerRevision }], serverNowMs, complete }`, the organizations that share out and offer the caller something in the held view, and that the caller would be vouched for toward (the same Cedar question as `visitors.attest`), each once, a person's offer before a team's; `view_too_old`, `sharing_in_off`; empty on a gateway in no enterprise |
| `guests.refresh { statement }` | a guest or a visitor, on its own session | replaces `visitor.refresh`; the visitor roster answers as at admission |
| `enterprise.renamePerson { person, displayName }`, `enterprise.suspendPerson { person }`, `enterprise.removePerson { person }`, `enterprise.restorePerson { person }`, each + admin fields | enterprise admin | new (E3): standing and name at the enterprise; `person` is the `PersonId`; `{ revision }`. The organization's `people.rename` goes away in E3 (a name is the enterprise's) |
| `enterprise.listPeople { query, after?, standing? }` | enterprise admin | new (E3): every person the enterprise holds, Suspended and Removed included, pages of 32, `{ people: [{ person, name, email, standing, organizations }], after }`; read through the relay as an admin read (E3 defines its wire call), because a view sends only the people section 3 allows |
| `person.recoverAdmin { organization, person, atRevision }` | enterprise admin | new; a signed request the organization applies if no admin in its own registry now is Active in a view at or after `atRevision` (an enterprise revision: roles are the organization's, standing is the enterprise's, so no registry revision is carried; `PersonLifecycle` `RecoverOnNamedRev`); audited by both |
| `invites.create`, `invites.list`, `invites.revoke`, `people.setRole`, `organization.getMembershipSource`, `people.remove`, `people.restore` | organization admin | stay: membership and role in the organization's registry; `people.remove` ends a membership locally (rule 5) and never changes the person's enterprise standing |
| `shares.getCandidates` | as today | also `elsewhere: [{ organization: { organization, name }, people: [{ id, name }], teams: [{ id, name }] }]`, the other organizations the caller may share with by `share.grant`'s own facts |
| `shares.set` | as today | subject: a person (`PersonId`) or a team (`organizationId` + group) |

Admin fields: every enterprise admin method takes `expectedRevision` and, in a
served enterprise, `idToken`, the token `enterprise.prepareChange` asked for
(left out in an enterprise of one). The gateway relays them as
`enterprise.admin { session: idToken, expectedRevision, change }`. Its answers
are the "Admin relay" column of section 5's mapping table. Who runs the sign-in for the token: the desktop starts it (OIDC
authorization code with PKCE, in the person's browser, once per change, with
the prepared `nonce`); its screen is ENT-6b's, the sign-in ENT-6c's and the
relay ENT-2d's. There is no silent `prompt=none` try first: a source with a live
session answers the ordinary request without asking anything.

Founding a served enterprise is the operator command `nessa enterprise found`
(section 10; hosting is self-host only for now). There is no product method for
it in E1: the desktop's "Create enterprise…" explains the command.

New refusals: `enterprise_not_joined`, `enterprise_view_too_old`,
`sibling_sharing_off`, `identity_source_mismatch`, `org_already_in_enterprise`,
`invite_spent`, `acceptance_stale`, `enterprise_last_admin`,
`org_has_admin` (for `person.recoverAdmin`), `enterprise_sign_in_required`, `invite_token_invalid`. The audit log keeps an invite's id inside its `Change::Invite`; the audit is read only by the authority and its operator, never sent to an organization. The authority's own refusals, as
built in E0b: `not_allowed`, `enterprise_of_one`, `invite_unknown`,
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
| E2 Organization link | join and leave, view cache, publication, organization rule, `SiblingTrust`, `enterprise.get`, `organization.*`; the two handoff rules below | E0b |
| E8 Stress harness | fixtures `enterprise`, `secondOrg`, chaos hooks | E0b |
| E6a Desktop mock | Settings › Enterprise, organization rule, people search, share dialog across organizations | E0b |
| E3 Identity lift | person facts out of the organization registry, standing split from role, `person.*` re-homed | E1, E2 |
| E4 Visitors and shares | PR 1 statement, admission, direct dial, offers; PR 2 share subjects, Cedar, candidates, ending rules | E2; merges after E3 |
| E5 Directory | `directory.*` | E2 |
| E6b Desktop build | the mocked screens | E6a approved |
| E7 Deploy | AWS: authority and shared user pool on the first stack; hosted composition | E1, E3 |

**ENT-1c, the rest of E1.** Each piece builds against the contracts above and
adds its rule to `design/features/enterprise/enterprise-membership.md` when it
lands: ENT-1c-ii-b the caller proof's domain, vectors and model (ENTORG-027);
ENT-1c-iii the proof on the wire and `CallerCheck` (ENTORG-022); ENT-1c-iv the
invite token, `InviteRef`, the view's `authorityTlsRoots` and `invites`
(ENTORG-023); ENT-1c-v the port move, the one answer mapping, `JoinTarget` and
the served client (ENTORG-024); ENT-1c-vi `serve` and `found` (ENTORG-025);
ENT-1c-vii the leave finisher (ENTORG-020's scenarios); ENT-1c-viii the
rotation audit and `rotate-key` (ENTORG-026); ENT-1c-ix the eval cutover. The
organization journal's record of followed rotations moves to ENT-2d (plan D10);
the durable enterprise of one is E3's (section 2). A
rule number goes to the pull request that merges first.

**Serve in the eval world (ENT-1c-ix).** The `enterprise` fixture in
`verification/eval/src/enterprise.ts` runs the real `nessa enterprise found`
and `nessa enterprise serve` commands (compiled with `nessa-server`'s `eval`
feature, which activates `nessa-eval-control/active`) over mutual TLS with a
local workload CA, per-organization Ed25519 caller proofs, and a local OIDC
issuer for admin ID tokens; the in-memory stand-in is deleted. In an eval
build, `nessa enterprise found --of-one <org>=<key>` seeds fixture enterprises
of one, `SqlEnterpriseStore::found` and `apply` answer `Unavailable` while
`Flag::EnterpriseStoreUnavailable` (`enterprise-store-unavailable`) is set in
`faults.json`, views and leave deadlines follow the world's simulated clock,
`/call` carries `x-nessa-eval-boot`, and `NESSA_ENTERPRISE_EVAL_LISTEN` serves
`GET /eval/health` and `GET /eval/records` (`infrastructure/served/eval_records.rs`)
with two-pass settled enterprise records and `authorityAudit`. Key rotation
runs the real `nessa enterprise rotate-key` command while `serve` is stopped.

The two handoff rules found in the E0b review are held since E2 (PR
`ENT-2a:`), each with its model: a finished leave keeps everyone the
organization bound or handed over (`enterprise-leave-carry`, ENTORG-011),
and a join never undoes a standing decision (`enterprise-join-standing`,
ENTORG-012). Section 3 states both.

### Invite token (ENT-1c-iv)

`NESSA-INVITE-1.` followed by the base64url (no padding) of the canonical JSON
body `{ v: 1, enterprise, enterpriseName, invite, organizationName,
expiresAtMs, issuedAtMs, authority: { origin, tlsRootSha256 }, viewKey }`,
written by the view's canonical encoder and read by its strict decoder; bounds
owned by Rust constants (origin 2048 bytes, the whole token at most 4 KiB), in
the generator's schema (`$defs/inviteToken`) and vectors.

The token is not signed (Saurav, 2026-12-17): a signature by the key it carries
adds nothing, since whoever swaps the key can sign again. Its integrity is the
channel the two admins hand it over, trusted on first use. To make a swap
visible, both admins' screens show `InviteToken::fingerprint()`: the first 10
bytes of SHA-256(`nessa-invite-fingerprint/v1` ‖ enterprise ‖ viewKey ‖
tlsRootSha256), the enterprise id as UTF-8 bytes with no length prefix (the 32-byte fields after it fix the split), in Crockford base32 as four groups of four characters. The
enterprise admin sees it beside the invite answer, the organization admin on the
join screen before accepting; comparing it (a call, another chat) is optional.
The invite id is random and works as a bearer secret until the invite is used,
withdrawn or expires, so the token is handled as a secret.

An organization that reads a token pins exactly that view key, TLS root and
enterprise (`InviteToken::pins()`): a first view under another key is dropped
(`UnknownKey`), a server under another root fails TLS, and a view signed after
later rotations is followed by `receive`. From its first verified view on, the
organization follows the TLS roots the latest view names
(`authorityTlsRoots`). TLS root rotation: the operator sets
`NESSA_ENTERPRISE_NEXT_TLS_ROOT`, so views name both roots; waits at least the
maximum age; switches serve's serving chain to the new root; then removes the
old one. An organization that fetched no view in that window fails TLS
(`Unreachable`) and needs a new token from its enterprise admin, read with `enterprise.renewLink`.

### `nessa enterprise` commands (ENT-1c-vi, ENT-1c-viii)

- `nessa enterprise serve`: one served authority. It takes the deployment lease
  (`leader::lead_with(Wait::UntilFree)`); other replicas stand by. Store: SQLite
  in the deployment's state, or Postgres through `NESSA_DEPLOYMENT_DATABASE_URL`.
  Signer: `AuthoritySigner::ensure` on the deployment secrets. Settings:
  `NESSA_ENTERPRISE_LISTEN` (address), `NESSA_ENTERPRISE_PUBLIC_ORIGIN` (the
  `AuthorityAddress.origin`, also the caller proof's audience: one origin
  setting), optional `NESSA_ENTERPRISE_NEXT_TLS_ROOT` (PEM). The serving
  chain comes from the deployment's workload credentials, and its root's SPKI
  hash is `AuthorityAddress.tls_root_sha256`. `POST /call` decodes the frame,
  runs `CallerCheck` with the connection's leaf hash, then `AuthorityCalls`.
  HTTP answers: a body that is not a request frame is 400 with a plain-text
  reason; a response that does not encode is 500; every decoded request gets a
  200 frame with its id, so `unauthenticated`, `not_allowed` and `unavailable` (a
  store fault, or the lease lost mid-call) are frames. A missing client
  certificate fails the handshake. Losing the lease closes the listener.
  Anyone may connect, so serve holds a bounded number of connections, each for a
  bounded time, and a bounded number of request bytes at once (`ServeLimits`).
  Each term start begins the leave finisher (ENT-1c-vii), reconciles the
  rotation audit and empties the nonce seen set. Serve neither reads nor
  refuses `NESSA_IDENTITY_*`; section 1's refusal is a served enterprise's
  gateway's.
- `nessa enterprise found --id --name --issuer --client --membership
  --first-organization-name`: an operator one-shot under the lease that founds one
  served enterprise through `EnterpriseStore::found` with `Actor::Authority`
  and prints `{ enterprise, revision, invite }` as JSON on stdout. It refuses an id already
  used, unless told `--if-absent`: then it leaves that enterprise as it is, prints
  a null `revision`, and still issues an invite. A product process never founds on start. A new enterprise holds no
  organization and names no admin, so the same run commits the first invite, as
  `Actor::Authority` with the operator as initiator in its audit, and prints its
  invite token and fingerprint as `invite`. The person who joins with it
  (`enterprise.join`), or with any other invite the operator issued before
  anyone joined, becomes the enterprise's admin and relays admin changes through
  their organization from then on.
  `nessa enterprise invite --organization-name <name>` (same lease and audit)
  issues another invite while no admin can, for example after the last admin's
  organization left.
- `nessa enterprise rotate-key`: runs only with every serve replica stopped
  (the leader and every standby); it takes the lease with
  `leader::lead_now(Wait::No)` and otherwise fails with "another replica leads
  this deployment", writing nothing. Initiator:
  `operator_of(&Initiator::operator(account_name::login())?)`; no login refuses. It
  reconciles, appends `RotationAsked { from }` (a failed or deposed append stops
  it: nothing rotates), calls `AuthoritySigner::rotate(epoch, from)`, appends
  `KeyRotated` or `RotationNotMade::Moved` (a lease lost after the ask appends
  nothing: the next reconcile settles the ask `Deposed`), and prints the
  evidence as JSON. Reconcile (`AuthorityHistory::reconcile`) records each kept
  rotation with no entry as `RotationFound`, settling the newest open
  `RotationAsked` with the same `from` and keeping its operator, or with no
  ask and no operator; then it settles every ask still open as
  `RotationNotMade::Deposed` (no run is in flight while a run holds the lease).
  Model: `AuthorityRotationAudit` (its own page, linked from the key rotation
  page) with EveryRotationAudited, InitiatorNeverInvented,
  EveryRotationAttributed, AuditNamesOnlyMade, DeposedNeverAudits, SettledOnce.

### Serve in the eval world (ENT-1c-ix, replacing the stand-in above)

- Store fault: flag `enterprise-store-unavailable` in `nessa-eval-control`'s
  `Flag::ALL`; the SQL store's `apply` (binds included) and `found` answer `Unavailable` while it
  is set (one place in `infrastructure/sql`, a no-op outside an eval build).
- Records: `GET /eval/records` and `GET /eval/health` on the loopback listener
  `NESSA_ENTERPRISE_EVAL_LISTEN`, compiled only into the eval build, keeping the
  stand-in's shapes (whole passes until two agree, `boot`) and adding
  `authority_audit`. The `x-nessa-eval-boot` header on `/call` is eval-only too.
- Stale views follow the world's clock (a warp past the maximum age), not a
  hook.
- The fixture makes a workload CA, a client certificate and an Ed25519 key per
  fixture organization, signs every call with a caller proof, dials over mTLS
  and pins the server root from the invite token. Admin calls carry an ID token
  from the eval OIDC issuer with `nonce = base64url(intent)`.
- The fixture founds with `nessa enterprise found` and joins its organizations
  with operator invites, as in production; its first organization's join names
  the eval admin.

### Crate layout

`crates/nessa-enterprise` holds the authority in three layers, and beside them `link`,
the organization's side: its link to an authority, the view it holds, what it
publishes, and the visitors it admits. The authority's layers:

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

# ENT-3 plan (rev 4): lift identity into the enterprise

Thread: "Lift identity into the enterprise" (P4 of `parallel-briefs.md`). Issue
nessa-agent#1884. Authority for every contract: `docs/design/enterprise-layer/contracts.md`
on main, plus the contracts PR `ENT-1: contracts every remaining stage builds against
(ENT-1c-c)` (lead thread, branch `claude/project-thread-84428y`, commit 3650744c), which
already carries what this plan needs from it (section 7 below). Based on main `6f479bd9`;
#2349 merged as f1ff0335.

**Rev 4** is the structural change after three review rounds. Round 3's structural
cause: each round fixed the model, not the authority that owns the fact. Model steps
were written as the design wished (`view_for` listing carried people, a members check
at start), without tracing them to the code and contract section that own the
behaviour today, or to the PR that will make it true; and several rules restated the
model's own guards. Rev 4 adds section 4b, one row per model step that differs from
today's code: its owner today, what that owner does today, and the PR that makes the
step true. Every rule is now stated over variables no guard mentions (the
enterprise's truth written down per revision, the provider's truth, the stores),
and each control was re-run against each rule alone. Branch rebased on main
(49753b41), so contracts.md on the branch is main's.

**Rev 3** answered review round 2. Its structural cause: rev 2's models collapsed the
boundary between the enterprise and the organization. They let the organization's
view list whoever the model liked, treated the three stores as one, treated every
principal as a person, and ignored moves between enterprises. Rev 3 puts that
boundary into the models: `view_for` decides whom a view lists (`IdentityLift`),
the catch-up mark and the outage fallback get their own model (`SignInCatchUp`),
each store is checked against the others at start (`OfOneRestart`), and every rule
is stated against the enterprise's truth at a revision rather than against a design
flag.

## 1. What E3 has to do (contracts §1, §7, §8, §10)

The enterprise owns who a person is: the id, sign-in bindings, verified email, display
name and standing. Each organization owns membership and role. Today all of it sits in
each organization's registry. E3 moves the person facts out, splits standing from role,
and re-homes the `person.*` methods. After E3 a hosted person's `PrincipalId` is their
`PersonId`, in every organization of the enterprise.

## 2. Findings (census of main `6f479bd9`)

1. **The registry mixes role and standing.** `registry/external.rs` keeps one row per
   (issuer, subject) with `Standing { Admin, Member, Removed }`, the provider's name,
   `token_issued_at`, the credential it leads to, and the feed cursor. `set_standing`
   writes the row, the membership's state and its role in one step, so a feed fact saying
   "member" re-opens a membership the organization disabled.
2. **Hosted principal ids are a hash.** `ids(issuer, subject)` makes
   `ext_principal_/ext_membership_/ext_credential_<sha256[..16]>`. `roster.rs::hosted_person`
   finds a person by hashing every row and comparing it with the principal: the one
   reverse lookup that breaks when ids stop being derived. Tests and eval stories
   hard-code the prefix: `nessa-client-core/tests/product/hosted.rs`, `roster_tests.rs`,
   `verification/eval/src/{people,live}.test.ts`, stories `hosted-gateway`,
   `hosted-roster-invites`, `hosted-sign-in-and-refresh`.
3. **Nothing durable cares about the id's form.** `PrincipalId` only checks non-empty,
   no surrounding whitespace, no controls, ≤ 256 bytes. Every SQL column keyed by a
   principal (conversations, shares, person links, directory grants, artifact marks,
   issues, agent accounts, webhooks, model ledger, turn accounts, session journal) is
   plain TEXT. Alpha has no migrations (Saurav 2026-11-30, 2026-12-06), so stores reset.
4. **The embedded enterprise of one is in memory.** `nessa-server/src/composition/enterprise_link.rs`
   founds a `MemoryAuthority` with `RandomIds` and an ephemeral signer at each start. Once
   principals are person ids, every restart would give everyone a new principal (ENT-1c
   plan D9, now ENT-3a).
5. **Personal gateways.** `nessa auth init` mints the owner's principal as a UUID;
   surfaces are `surface:<id>`, kind Integration. ENT-2c binds an of-one member without
   hosted sign-in with subject = principal id under the gateway's local issuer.
6. **Readers of names.** `people::name_of` (registry principals' display name) feeds
   group views and the publication; `PersonAdmin::names` feeds note and comment authors
   (`product/conversation.rs`, `artifact_comments.rs`, `state.rs`). `person.rename` writes
   `person_renames`.
7. **Session admission.** `application/session.rs` admits on credential + membership
   `is_active()`, then `admit_session` asks Cedar. Standing is not a separate input.
8. **Feed and listing runners** start in `nessa-server/src/composition/identity.rs`
   (`HostedSignIn::follow`, task `directory_feed`) and write the registry through
   `ExternalMembers::{apply, resync}`. Sign-in waits for `caught_up`.
9. **The org link binds members itself.** ENT-2c's link pass derives each member's
   binding (`RegistryPerson.sign_in`, `member_binding`) and binds the ones its view does
   not list. Once principals are person ids, members are already people.

## 3. Design

### 3.1 Who owns what after E3

| Fact | Owner (only writer) | Read by the organization through |
|---|---|---|
| Binding (issuer, client, subject) → person id | enterprise (bind; a follower fact for a pair never bound) | the held view |
| Provider listing, provider role, provider name and email | enterprise, directory follower only (the first bind, for a source with no follower) | the held view (derived fields) |
| Admin standing (Active, Suspended, Removed), admin name | enterprise admins only | the held view (derived fields) |
| Follower caught up since its takeover | enterprise record, follower only, under its fence (one revision at takeover, one at catch-up; a source with no follower is always caught up) | the held view |
| Which organizations carry a person (bound them, or kept them through a join or leave) | enterprise (`carry`, ENT-2a; today read only by leave and bind) | from ENT-3b, the held view: `view_for` lists to an organization the people it carries (served) or every person (enterprise of one), whether or not they are published yet. **Today `view_for` (`domain/view.rs:222-266`, contracts §3) sends only published members, Listed organizations' members and needs: 3b changes it** |
| Directory cursor and resync time | enterprise record, follower only | nothing |
| Membership (principal = person id), role, ended locally | organization registry | itself |
| Roster invites, newest token time and role for a token-claim role | organization registry | itself |
| Role changes' evidence | organization registry (`membership_transitions`) | itself |
| Standing changes' evidence | enterprise audit | `enterprise.people`, audit |
| Last applied signed view and pinned keys | organization's link store (leader set) | itself, re-checked through `signer::receive` on load |

The view carries derived fields only (model `PersonFacts`): standing is Removed if
the admin removed; out (Suspended) if the admin suspended or the provider does not
list the person; else Active. Name is the admin's, else the provider's. Only an
admin's removal is final; a provider re-add undoes a provider removal (WorkOS re-add,
Cognito restore keep working, rule 13). A bind on an existing person changes nothing.

The registry keeps no binding, standing or name for a person: `external.people`,
`external.transitions`, the feed cursor, `person_renames`, a Human principal's
`display_name` and `hosted_person`'s hash lookup go.

### 3.2 A first sign-in (models `IdentityLift`, `SignInCatchUp`)

1. The verifier checks the identity token (unchanged).
2. If the held view does not list the pair: `AuthorityApply::bind`. The authority
   answers `Bound { person, revision }` only while its follower is caught up and
   never for a removed person (`person_removed`); in a served enterprise the bind
   commits `carry` for this organization when it did not carry the person yet (code
   today, `change.rs:800-815`), and from 3b `view_for` lists carried people, so the
   view at `revision` lists them (`FirstSignInListed`). In an enterprise of one the
   bind writes no carry (`binder` is `None`), and from 3b `view_for` lists every
   person of an enterprise of one, so the view at `revision` lists them too.
3. If the held view lists the pair and the authority is reachable: one feed refresh
   (`enterprise.view`; `NotModified` answers the current revision) to learn the
   current revision. If it is not reachable: admit from the held view, whatever its
   caught-up mark says (contracts rules 5 and 6: an outage never locks an
   organization out of its own work; `NoOutageLockout`). A bind needs the authority
   and is refused `Unavailable` when it is down.
4. The organization admits only from a view at or after the learned revision which
   lists the person Active and, when the sign-in reached the authority, says the
   follower is caught up. The first admission creates the membership with principal
   = person id, credential id derived from it, role per 3.4.
5. Anything else: `Unavailable` (retry), as today's `caught_up` gate.

Residuals, stated in `NoAdmitBehindProvider`: a sign-in already under way when the
follower is replaced is ordered before the takeover; a sign-in during an outage is
admitted from the held view; before any takeover the follower's own polling lag is
the feed's.

### 3.3 Standing at the organization, decided in Cedar

- `AccessSnapshot` gains `standing` and `view_revision`, read through a new nessa-auth
  port `PersonStandings` (gateway adapter over `ViewCache`). Every authorization that
  already reads the snapshot (`validate_current` per request, `admit_session`,
  `ResumeSession`, refresh) passes it to Cedar as `context.standing`; the admission
  policy permits only Active. Not listed in the held view, or no view held: refused.
- The live-session sweep runs on every view apply through the same policy; it ends
  sessions sooner, it is not what keeps a removed person out (`CheckEachRequest`).
- The view is kept across restarts (link store) and re-checked on load
  (`PersistView`).
- A view saying Active never re-opens a membership the organization ended.
- **Principals that are not people** (round 2 M7). `context.standing` is the
  standing of the person a principal acts for: a Human principal's own; an agent
  account's, app credential's or outside-app key's owner (they already end with
  their owner's membership: to verify in 3c); a surface (`surface:<id>`,
  Integration) acts for no person and gets `not_a_person`, which the policy
  permits only for kind Integration. The cost per request is one map read in the
  held view and one more context attribute on the Cedar call the request already
  makes; no new Cedar call.

### 3.4 Roles (model `PersonFacts`)

- Role source per organization: **Provider** (only in an enterprise of one, with a Feed
  or Listing source): each view apply turns `provider_role` into the membership role,
  recorded in `membership_transitions` (cause provider). **Token claim**: the token's
  role at the organization with today's newest-`iat` rule (rule 14; not a provider
  role). **Organization**: invites and `person.setRole` only; a served enterprise is
  always this.
- The last-admin guard (IDP-010) moves onto the membership role
  (`roster.rs::change_standing` reads `Standing::Admin` rows today).
  A provider demotion of the organization's last admin is not written either
  (contracts rule 7): the registry keeps the admin, records the provider role it did
  not apply (cause provider, `membership_transitions`), and applies it once another
  admin exists. The follower's own write (the provider role in the record) is never
  refused, so its cursor advances. A provider that stops listing the last admin
  leaves them out (standing is the enterprise's, rule 7 governs admin changes): the
  remedy is to list them again at the provider, or the gateway's local owner
  recovery; `person.recoverAdmin` is for a served enterprise only. `PersonFacts`
  models it (`LastAdminKept`, control `KeepLastAdmin`).

### 3.5 Membership sources one level up (rule 14)

- **Feed, Listing:** the follower runs where the authority runs, under that leader
  (embedded of-one: the gateway's leader; served: `serve`, ENT-1c-vi). It writes
  `SyncPerson { binding, listed, provider_role?, name, email, cursor }` and
  `Resync { listed, cursor, taken_at_ms }`, actor Authority, under the store's fence.
  These never meet the last-admin rule (a provider can take out the last admin;
  `person.recoverAdmin` covers it), so the cursor always advances. A fact for a pair
  never bound makes its person. In an of-one with this source, the first sign-in of a
  listed person creates the membership.
- **Roster:** invites stay at the organization. At first sign-in the organization
  matches a waiting invite against the verified email of the identity token being
  signed in with (as today, `external.rs:597-606`), not a copy in the view: a check
  holds only for what it looked at. Creating the membership with the invited role is
  the registry's existing invite-use write. For a source with no follower (roster,
  token claim) the bind carries the token's verified email and name, and the
  enterprise updates the record's provider email and name from it on every bind (the
  enterprise stays the only writer; a bind that changes them is a new revision). In an of-one the provider user (`MemberManagement`,
  Cognito) and its request outbox stay with the organization's roster code; the
  outbox reads the provider subject from the person's binding in the view instead of
  `ProviderRequests::subject_of`.
- **Token claim:** unchanged, at the organization.
- Served enterprise membership: invites or a token claim naming the organization
  (open question 1, with ENT-2d).

### 3.6 Methods

- `enterprise.person.rename/suspend/remove/restore` (enterprise admin): admin changes
  at the authority writing the admin fields. In an of-one, in process (admins are the
  organization's admins); served, relayed with the caller proof (ENT-1c-v). In an
  of-one with a Cognito roster, remove/restore also disable/enable the provider user
  through the organization's existing provider outbox.
- `enterprise.people { query, after?, standing? }`: wire read call
  `enterprise.admin.people` (admin caller, pages of 32, Suspended and Removed
  included), defined in ENT-3d.
- `person.remove/restore` stay org-admin, membership only. `person.rename` goes when
  `enterprise.person.rename` arrives, in the same PR as names moving (3c).
- `PersonAdmin::names`, group views and the org-rules snapshot read names from the
  held view.

### 3.7 Personal gateways

`nessa auth init` opens or founds the durable enterprise of one (3.8) and binds the
owner as (issuer `nessa-local:<gateway>`, client `owner`, subject `owner`): constant,
so the registry keeps no binding. The owner's principal is the person id answered,
display name the account name. Surfaces stay `surface:<id>`. ENT-2c's "subject =
principal id" rule goes with the link's binding pass (3.9).

Round 2 M8, the constant binding's edges:
- The authority refuses a bind whose issuer is `nessa-local:<X>` unless the caller is
  X's own enterprise of one; a served authority refuses every `nessa-local:` issuer
  (`identity_source_mismatch`). So no other gateway can claim an owner.
- A gateway whose only person is a local owner has no sign-in a served enterprise
  can bind: its acceptance leaves out `nessa-local:` bindings, and `enterprise.join`
  refuses such an organization with `identity_source_mismatch` (ENT-2d builds the
  join; told there).
- `auth init` runs offline against the local stores under the same store lock the
  gateway takes, and refuses while a gateway holds it.
- `recover-owner` binds the same constant pair, so it gets the same person back.

### 3.8 Durable enterprise of one (model `OfOneRestart`, ENT-3a)

Three stores, all in the leader's `SQL_STORES` set so they move together on a leader
change or a restore: `enterprise-of-one.sqlite3` (`SqlEnterpriseStore`: the record and
its audit), the deployment secrets (the `rotating-signer` keyring via
`AuthoritySigner::ensure`), and `enterprise-link.sqlite3` (pinned and dropped keys and
the last signed view; served gateways use it too). A start refuses, naming the lost
store pair and the recovery (restore matching copies, or reset the deployment's
people), when (round 2 M6, any store lost or restored from an older copy):
- (from ENT-3c, when principals become person ids) a Human principal in the
  registry is not a person in the record (record lost, or restored from a copy older
  than a sign-in). Before 3c hosted principals are `ext_principal_<hash>` and the
  link pass binds them to other ids, so 3a cannot make this check (round 3 B2);
- the link store's pinned enterprise is not the record's enterprise (record lost and
  founded again);
- the link store's last view is newer than the record's revision (record restored
  from an older copy; otherwise the organization would go back, and the enterprise
  would sign a second, different view at a revision the organization already holds);
- the keyring's current key is neither the pinned key nor one `PinnedKeys::behind`
  reaches through kept rotations (missing, or restored from before a rotation).
Link store lost alone: re-pin the deployment's own key and enterprise (only an
enterprise of one may). A missing keyring is not re-keyed, unlike a missing link
store: an unreadable secrets store looks the same as a lost one, and re-keying on a
read failure would silently fork the key. Record restored and link store lost
together after an admin removal: no check sees it, the person comes back Active;
accepted, and the refusal's recovery advice says to restore record and link store
from the same moment. The registry is not in `SQL_STORES` (`leader.rs:96-103`) and
does not move with the three; the members check is what compares it. If the stored sign-in source differs from the settings,
`SetOwnIdentity` (actor Authority, of-one only). Switching issuer gives everyone new
person ids under the new issuer, as hashed ids do today; switching back finds them.
A join retires this record and a finished leave makes one: both cross from the
embedded store to the served one, which is ENT-2d's rule (finding 6 of the ENT-1c
plan); ENT-3a only makes the of-one durable.

### 3.8b Joining and leaving with split fields (round 2 M5)

`standing_relaxed` (ENT-2a, join) compares the admin standing only: provider fields
belong to a source, and a join changes the source. On a move between enterprises the
provider fields and the caught-up mark start again under the destination's follower,
and `carry` (ENT-2a) decides whom the destination's views list. ENT-2d builds the
moves; ENT-3b gives it the split record. Told the ENT-2d owner in section 7.

### 3.9 Publication

Members are the registry's memberships' principals, which are person ids. The link
pass stops binding; `RegistryPerson.sign_in`, `external_sign_ins`, `member_binding`
go.

## 4. Models (rev 3, branch `claude/project-thread-4uiral`)

| Model | Page | States | Rules | Controls |
|---|---|---|---|---|
| `IdentityLift` | `enterprise/identity-lift.md` | 1,416 | PrincipalIsPerson, AdmitOnlyListedActive (against the enterprise's truth written per revision), NoServeOut, NoBindForRemoved (no carry after removal), RemovalReachesView, FirstSignInListed | 7 |
| `SignInCatchUp` | `enterprise/sign-in-catch-up.md` | 1,032 | NoAdmitBehindProvider, NoBindForGonePair (provider truth at takeover; a takeover need not be behind), NoOutageLockout (`ENABLED Admit`) | 4 |
| `PersonFacts` | `enterprise/person-facts.md` | 1,880 | AdminDecisionHolds (against views applied at or after the decision), LocalEndHolds, RoleIsTheOrgs, LastAdminKept | 5 |
| `OfOneRestart` | `enterprise/of-one-restart.md` | 1,568 | PersonStable, ViewsApply, FollowsPinnedEnterprise, ViewNeverGoesBack, SourceFollowsSettings, RefusesOnlyOnLoss (losses since the last start that ran; a spurious refusal after a re-pin now breaks it) | 6 |

Every control was run against each rule alone with the `Healthy` guard removed: each
breaks exactly the rule its probe names (one exception, stated on its page: opening
another enterprise's record also takes the view back). Every witness breaks. Rules
state outcomes against the enterprise's truth and the stores at a revision, not the
design's flags. Bounds that keep the models under 2,000 states are stated on each
page (OfOneRestart: one copy, at most one loss or record plus link store; PersonFacts
leaves the provider's role out where no organization reads it).
Kept: `PersonLifecycle`, `EnterpriseView`. Superseded pages (contracts §8):
`auth-directory-feed` (its rules move to the enterprise follower: fence plus expected
revision), `auth-membership-sources` (keeps roster and token), `auth-person-names`.

## 4b. Trace: each model step, its owner today, and the PR that makes it true

| Model step or rule | Owner today (code, contract) | What it does today | Made true by |
|---|---|---|---|
| IdentityLift `Listed`: a served view lists carried people | `nessa-enterprise/src/domain/view.rs:222-266` `view_for`; contracts §3 `view_for` | sends published members, Listed orgs' members, needs; never reads `carry` | ENT-3b: `view_for` adds carried people as membership rows of this org (wire fields unchanged; contracts §3 edit); `prop_entid_009_*` |
| IdentityLift `Listed`: an of-one view lists everyone | same | of-one is only a flag (`view.rs:340`); bind writes no carry (`change.rs:800-802`) | ENT-3b: `view_for` lists every person of an enterprise of one; contracts §3 |
| `Bind` answers `Bound{person, revision}` | `AuthorityApply::bind` (ENT-2c), contracts §6 | answers the person only | ENT-1c-iii (lead) on the wire; ENT-3b in process |
| `Bind` refused for a removed person | `change.rs` bind, `Refusal::PersonRemoved` | already true | none |
| `Admit` from a view at or after the revision, listing Active | `nessa-auth` `HostedCredentials::verify` + `admit_external` | admits from the registry row, gated on `caught_up` (`identity_verifier.rs:197`) | ENT-3c |
| `Request` reads the view's standing (`CheckEachRequest`) | `session.rs:122` `validate_current` (plain Rust, `membership.is_active()`), `admit_session` (Cedar) | standing is not an input | ENT-3c: `PersonStandings` port, `context.standing` |
| `PersistView` | gateway `ViewCache` (memory) | lost at restart | ENT-3a: link store |
| `PrincipalFromPerson` | `registry/external.rs:367-382` `ids()` | sha256 of the pair | ENT-3c |
| `RemovalInView`, PersonFacts `Eff` | `PersonRecord.standing` (one field); contracts §2 `SyncPerson { standing }` | one standing field | ENT-3b: field split; contracts §2 (`SyncPerson` writes listing, not standing) |
| SignInCatchUp `caught` in the record and the view | `identity_verifier.rs:187` `caught_up` (gateway memory) | org-local flag | ENT-3b record field (follower unwired); ENT-3c switch |
| SignInCatchUp `Takeover`, `Follow` | `nessa-server/src/composition/identity.rs` `HostedSignIn::follow` | writes the registry | ENT-3b port over the authority, unwired; ENT-3c switch |
| SignInCatchUp outage admit (`HeldViewInOutage`) | none (no view-based admission today) | | ENT-3c |
| PersonFacts `LastAdminKept` for provider roles | `roster.rs::change_standing` (IDP-010), contracts rule 7 | guards `Standing::Admin` rows | ENT-3c: guard on the membership role, provider cause included; rule 7 text in 3b |
| PersonFacts `LocalEndHolds`, `RoleIsTheOrgs` | registry `set_standing` (role, standing, membership together) | a feed fact re-opens an ended membership | ENT-3c |
| OfOneRestart stores | `composition/enterprise_link.rs` (memory, ephemeral signer, founded each start); `leader.rs:96-103` `SQL_STORES` | nothing durable | ENT-3a |
| OfOneRestart `CheckEnterprise`, `CheckRevision`, key check | none | | ENT-3a |
| OfOneRestart `CheckMembers` | none | | ENT-3c (needs principals = person ids) |
| OfOneRestart `FollowSettings` (`SetOwnIdentity`) | contracts §2 (#2349) | not in code | ENT-3a |

Model steps not listed match today's code.

## 5. Feature rules (enterprise-identity.md)

- **ENTID-009** [model]: identity-lift#PrincipalIsPerson, #AdmitOnlyListedActive,
  #NoServeOut, #NoBindForRemoved, #RemovalReachesView, #FirstSignInListed;
  sign-in-catch-up#NoAdmitBehindProvider, #NoBindForGonePair, #NoOutageLockout.
- **ENTID-010** [model + prop]: person-facts#AdminDecisionHolds as `prop_entid_010_*`
  over `decide`/`view_for` in 3b; #LocalEndHolds, #RoleIsTheOrgs, #LastAdminKept are
  registry rules, checked in 3c.
- **ENTID-011** [model]: of-one-restart (all six rules), `spec_entid_011_*` start
  refusal scenarios in 3a.
- ENTID-002/008 wording: 002 says a person's id is the same in every organization of
  the enterprise (not "never changes": an issuer switch in an of-one gives new ids);
  008 says standing is the enterprise's derived standing. Fixed in 3b's feature edit.
- ENTID-005..008 get their required scenarios in 3b/3c/3d.

## 6. Pull requests, in order (rev 2)

| PR | Builds | Needs | Leaves main with one writer because |
|---|---|---|---|
| ENT-3a `ENT-3: an enterprise of one keeps its people across restarts` | the record store, the keyring via `ensure`, the link store (pinned key and enterprise, last view), start checks for enterprise, revision and key (the members check waits for 3c), `auth init` founds and binds the owner, `SetOwnIdentity`, contracts §5 | #2349 | nothing reads person ids yet; OfOneRestart; `spec_entid_011_*` |
| ENT-3b `ENT-3: the person record keeps provider facts apart from admin decisions` | PersonRecord field split and derived view fields, `SyncPerson`/`Resync` in `decide` with property tests, follower caught-up field, bind's revision and provider email/name from the token for sources with no follower; `view_for` lists carried people (served) and everyone (of-one); contracts §2, §3 edits; the follower port over the authority, **not wired** | 3a; lead told before merge (view fields, `v1.json`) | the registry follower is still the only one wired; PersonFacts rules as property tests `prop_entid_010`; `prop_entid_009` for `view_for` |
| ENT-3c `ENT-3: an organization signs people in through the enterprise` | one switch: registry follower out and enterprise follower in; registry lift; sign-in path; `PersonStandings` + Cedar `context.standing` per request; roles; roster by verified email; provider outbox reads the view's binding; names from the view with `enterprise.person.rename` in of-one (and `person.rename` gone); publication; `ext_*` ids gone; tests and eval stories | 3b | standing, names and bindings switch owner in this one PR; IdentityLift; ENTID-005/006/008/009 scenarios; stress `personOffboard`; supersedes the three auth pages |
| ENT-3d `ENT-3: enterprise admins manage people` | `enterprise.person.suspend/remove/restore`, `enterprise.people` + wire read call; served relay | 3c; served relay ENT-1c-v | PersonLifecycle; ENTID-003/007 scenarios |

Served sign-in (a served gateway's first bind over the wire, the follower in `serve`)
works only after ENT-1c-v (client) and ENT-1c-vi (`serve`); 3c ships it behind the
existing `enterprise_not_configured` path until then, tested in process. 3c is large:
if it must split, it splits by crate with the switch last, never leaving two writers.

## 7. Contract items

#2349 merged (f1ff0335) with: durable of-one is ENT-3a, `SyncPerson`/`Resync`,
`provider_role`, `Bound { person, revision }`, bind refused while catching up,
`SetOwnIdentity`, views carry admins, `enterprise.person.*`, `enterprise.people`.
The lead thread takes §6's bind answer revision into ENT-1c-iii. ENT-3 edits
contracts.md itself, in the PR whose code each item describes: the organization's kept
view and pins (§5, ENT-3a); the PersonRecord writer split, derived view standing and
name, `directory.caught_up`, sync outside the last-admin rule, token claim out of
`provider_role`, admit from a view at or after the learned revision (§2, §3, ENT-3b).
ENT-3b changes view fields, which the wire schema (`protocol/enterprise/v1.json`,
`generate.py`) and ENT-1c-iii..vi build on: tell the lead thread before it merges.
Round 2 M3: contracts.md (E3 list in §2) cites `NoRemovedSignIn` and `NoStaleBind`,
which no model defines; 3b renames them to `identity-lift#AdmitOnlyListedActive` (with
the learned revision) and `sign-in-catch-up#NoBindForGonePair`. Round 3: 3b also edits
§3 `view_for` (carried people, of-one lists everyone), §2 `SyncPerson` (listing, not
standing) and rule 7's text (a provider's facts are not admin changes; the last
admin's role is kept against a provider demotion), and tells the lead thread first,
because ENT-1c-iii..vi build on view fields and `v1.json`. The pins move from the registry to the link
store: that is a §5 contract change, made in ENT-3a. `enterprise.admins` rows are
`{ person: PersonId, name, organization: OrganizationId }` (the home org), confirmed to
the people screens thread (#2351); 3b writes it out.

## 8. Open questions

1. **Served membership source.** An organization that joins a served enterprise with a
   Feed or Listing source becomes Roster or token claim; the feed is enterprise-wide.
   Owner: ENT-2d with E3.
2. **Owner bind at `auth init`** (3.7) rather than at first gateway start.

## Review round 1 (2026-12-18), how each finding was settled

1 standing two writers → 3.1 split, PersonFacts. 2 restart re-admits → kept view, no
Unlisted admission, IdentityLift Restart. 3 known member skips the gate → refresh +
`caught_up` in the view, outcome rule NoAdmitBehindProvider. 4 sweep race → per-request
`context.standing`, CheckEachRequest. 5 name writers → provider/admin names, names move
in 3c only. 6 token role → organization's. 7 follower vs last admin → exempt. 8 three
stores → leader set, start refusals, ENT-2d handoff named; OfOneRestart loses each.
9 two followers after 3b → 3b unwired, switch in 3c. 10 missed readers → 3.5/3.6/3.4.
11 owner binding → constant subject. 12 contract text → sent. 13 vacuous rule →
AdmitOnlyListedActive. 14 controls → checked one rule at a time. 15 Needs → table. 16
issuer switch → 3.8. 17 Cedar → per-request policy and sweep through it.

## Review round 2 (2026-12-18), how each finding was settled

B1 first sign-in never listed → bind commits `carry`, `view_for` lists carried people;
IdentityLift ListCarried/FirstSignInListed. B2 refresh on every sign-in breaks rule 6
→ refresh only when reachable, held view otherwise; SignInCatchUp with a network
toggle. M3 vacuous rules → RemovalReachesView, NoBindForRemoved, AdminDecisionHolds
against derived standing; contract rule names fixed in 3b. M4 recoverAdmin in an of-one
→ provider-cause writes exempt from IDP-010, stated remedy, demotion modelled. M5
moves → 3.8b. M6 rollback → four start checks, OfOneRestart Backup/restore, pinned
enterprise and view revision. M7 non-person principals → 3.3. M8 owner binding → 3.7.
Minors: caught field costs one revision per takeover and one at catch-up (3.1);
LocalEndHolds/RoleIsTheOrgs move to 3c (§5); ENTID-002/008 wording (§5); 3a row names
the link store; pins move is a §5 change (§7). The unlisted nudge (a listing source
nudges the follower when a sign-in's pair is unlisted) stays as today, at the
enterprise follower.

## Review round 3 (2026-12-18), how each finding was settled (rev 4)

B1 `view_for` ignores carry and of-one → 3b changes `view_for` and contracts §3,
traced in 4b. B2 members check refuses hosted gateways before 3c → that check moves
to 3c. M1 an outage during catch-up locks members out → the held view admits whatever
its mark, `NoOutageLockout` with control `HeldViewInOutage`. M2 guard-restating rules
→ `NoBindForGonePair` over provider truth (takeovers need not be behind),
`AdmitOnlyListedActive` over the enterprise's truth per revision, `NoBindForRemoved`
over carry, `AdminDecisionHolds` over applied views; `RoleIsTheOrgs` stays a
single-writer rule whose controls are second writers. M3 `RefusesOnlyOnLoss` blind to
a wrong refusal → losses since the last start that ran; the reviewer's spurious
refusal now breaks it. M4 keyring rollback or rotation → check through
`PinnedKeys::behind`; record and link restored together after a removal is accepted
and stated; registry outside `SQL_STORES` stated. M5 stale email → match the token's
email; bind updates provider email and name for sources with no follower. Minors:
SignInCatchUp states both modes; rule 7 edit in §7; keyring vs link store loss reason
in 3.8; rebased on main.

## 9. Not verified

- Where the live-session sweep subscribes today (registry `subscribe()`); 3c must find
  the one owner and add the view revision to it.
- Whether any desktop code reads a principal's shape (census found no `ext_` in
  `src`, `packages`, `src-tauri`).

## Review round 4 (2026-12-18), OPEN: work paused here at Saurav's request

Verdict: not clean (5 majors). Not yet fixed in models or plan; whoever picks this up
starts here. Branch `claude/project-thread-4uiral` (local only, not pushed; bundle
`wip/ent-3-models.bundle`, base origin/main 49753b41, head 7578cd71).

- M1 IdentityLift `Truth` is built from the same `Listed` as `Current`, so
  AdmitOnlyListedActive is still the guard restated (a served view listing everyone
  passes every rule). Fix: `Truth.p == IF mode="ofOne" \/ carried THEN bound ELSE
  None` (from contracts, not `Listed`); 3.2 must say "the view has a membership row
  of this org"; add "a served org admits only people it carries"; model a person
  listed only through a sibling Listed org (today's `view_for` sends their bindings,
  so 3.2 would skip the bind).
- M2 3b's "carried people as membership rows of this org" breaks readers:
  `visitor.rs:120` `active_member_here`, `visitor.rs:134` `share_path` read
  `view.is_member`. Send carried people in a separate field (contracts §3) or fix
  every `is_member` reader in 3b. Add a "readers today" column to 4b (grep each
  changed accessor).
- M3 SignInCatchUp `behind` contains `~caught`. Fix (reviewer verified):
  `behind' = behind \/ (pend.reached /\ pend.start >= took /\ gone)`.
- M4 Key check cites `PinnedKeys::behind` (`view.rs:463-475`), which is the refusal
  detector; a keyring restored from before a rotation holds a dropped key that
  `rotated` refuses. State the real check (current key pinned, or reachable from a
  pinned key through `rotated`; dropped key refuses) and add rotation + keyring
  restore to OfOneRestart.
- M5 3a lacks the members check, so PersonStable breaks (sign in, stop, lose record
  and link store, start: k gets a new person). Check in 3a that the registry's
  `external.people` bindings resolve in the record (bindings exist before 3c), or
  model 3a's state and state the residual.
- Minors: 4b row for bind-busy while catching up (nothing implements it; say the
  unwired 3b `caught` field's initial value, else every bind is refused); promote
  "after a lone link-store loss the next start runs" to a rule; keyring+link-store
  pair is unexplored and would re-key (contradicts 3.8); §4 "each control breaks
  exactly its rule" is false for RemovalInView, FeedWritesOnlyEnterprise; PersonFacts
  has one person so "kept admin applies once another admin exists" is never seen;
  §4 heading says rev 3; paths are `adapters/local/registry/{external,roster}.rs`.
- Structural cause still present: rule ghosts defined from the model's own design
  definitions (`Listed`, `caught`, `kept`) instead of contracts.md facts; 4b traces
  writers, not readers.

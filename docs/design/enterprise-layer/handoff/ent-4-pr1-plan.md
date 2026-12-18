# ENT-4 PR 1: visitor statement, admission, direct dial, offers (plan rev 4)

Thread: "Plan enterprise visitors and shares" (piece P5 of
`parallel-briefs.md`). Issue: nessa-agent#1884. Contracts:
`docs/design/enterprise-layer/contracts.md` on main at `f1ff0335` (wins over
this plan). Feature file: `design/features/enterprise/visitor-sessions.md`.
Existing models: `VisitorSession`, `VisitorConnection`, `OfferDelivery`.
New models (checked with TLC 1.7.4, in `ent-4-models/`): `VisitorEndRace`
(771 states), `VisitorWindows` (481), `VisitorAgeTimer` (107, with a
liveness property), `VisitorGateCache` (55). Every design flag set FALSE
breaks its rule; every witness is reachable. Merges after
ENT-3; tests naming a person depend on ENT-3's `PrincipalId` = `PersonId`.

## Review history and the structural cause

Round 1 (4 blockers): visitors reused Track G's roster and policy. Rev 2 gave
them their own types. Round 2 (2 blockers, 12 major): the visitor types were
separate, but the shared seams under them still assumed Track G: the
gateway-wide closure reader, `is_guest` credential-prefix dispatch at about a
dozen sites, `change_offers` raising A's registry revision on every save,
composition inside the native-pairing arm, an in-memory roster, and a crate
graph that cannot hold the planned files. The models also left out refresh,
time, restart and per-vouch revisions.

Rev 3's structural change: **the kind of a session is one fact with one
owner**. `AuthenticatedSession` carries `SessionKind { Person, App, Guest,
Visitor }`, set once by whoever authenticated it; every site that today asks
`is_guest` (prefix) matches on the kind instead, so the compiler finds every
site that must decide what a visitor does, and no code infers a kind from a
string. Each per-kind resource (closure reader, roster, share matching,
refresh, journal) is routed by that kind. Visitor composition hangs off the
enterprise link, never off native pairing. The models now cover refresh,
close, time, restart and per-vouch revisions.

## Round 3 and the re-scope (rev 4)

Round 3 (1 blocker, 6 major, 10 minor; `ent-4-pr1-review-3.md`) found the
same shape one level lower: the session kind is one fact up to
`AuthenticatedSession`, but the decisions it must steer sit behind ports in
nessa-conversation and nessa-issues whose subject is a bare
`(organization, principal)` (`GroupClosureReader::closure`, `AccessSubject`,
`member_now`). After three rounds the project rule is to stop patching and
change the structure, so rev 4 changes where the line between PR 1 and PR 2
falls rather than adding more glue:

- **A PR 1 visitor session reaches no content.** Its method set is
  `visitor.refresh`, `visitor.hangUp` and `visitor.status` (its own standing),
  answered by `product::visitor` alone. The socket routes `SessionKind::Visitor`
  only there; Cedar `visitor.call` permits only those methods (ordered forbids,
  first `not_visitor_method`). A test calls every other product method as a
  visitor and gets `forbidden`. So no closure reader, `AccessSubject`,
  `member_now`, Track G share matching or `principal_in_use` changes in PR 1.
- **PR 2 owns the typed subject**: `AccessSubject::Visitor { signer, person }`
  and a typed `ClosureSubject` through `GroupClosureReader`, nessa-conversation
  and nessa-issues, `member_now` false for visitors, Track G share rows matching
  only guests, `principal_in_use`, and the cross-org share permits. That is
  exactly where PR 2 already adds share subjects and Cedar, so the port change
  lands once, with the first reader that needs it.

## 0. Scope

PR 1: statement, admission, direct dial, offers, standing, gate, sweep,
journal. PR 2: cross-org share subjects, `share.cross_org_*`, candidates,
rule 9, and the production offer writer (share writes). In PR 1 nothing in
production writes an offer, so production dials are refused `no_offer`;
tests and the eval world write offers through an eval-control route compiled
only with feature `eval` (a test asserts the production build lacks it).

## 1. Owners (gate 15)

| Fact | Owner | Where (crate) |
|---|---|---|
| Session kind | the authenticator that admitted it, carried in `AuthenticatedSession` | nessa-auth `application::session` |
| Statement envelope and kinds | `domain::org_statement` (+ `VisitorSession`) | nessa-auth |
| `PersonId` format | nessa-enterprise; `VisitorClaim::try_from(VerifiedStatement)` parses it (malformed if not) | nessa-enterprise domain |
| Whether A vouches | Cedar `visitor.vouch`, ordered forbids | nessa-enterprise `infrastructure/cedar` |
| Vouch record | A's session journal, `SessionEvent::Vouched` / `VouchRefused`, appended before the statement is returned (journal down: no statement) | nessa-auth journal, written by A's gateway |
| Effective rule of an organization | `effective_rule(snapshot, &EnterpriseView)` (extracted from `product/enterprise.rs:188-212`), used by `org.policy.get`, vouch and standing | nessa-gateway `enterprise::application` |
| B's held view | `ViewCache`, now `Arc<EnterpriseView>` and a `watch` bumped after each applied view | nessa-gateway `enterprise` (PR 1 makes these changes itself) |
| Signer keys | `keys_of(view, signer)`: pure lookup; `SiblingTrust::vouches` removed | nessa-gateway `enterprise` |
| Facts for standing | `visitor_facts` (existing) + offer facts + reach + B's rule, from one view snapshot | nessa-enterprise domain |
| Whether a visitor may be admitted, refreshed, act | Cedar `visitor.admit` / `visitor.call` on entity `Visitor`, ordered forbids | nessa-enterprise `infrastructure/cedar` |
| Visitor sessions (per window), newest statement per (signer, person) | `VisitorRoster`, holding the one `HeldStatements` (existing type, now the store) | nessa-gateway `enterprise::visitor` |
| B's offers | `OfferLedger` beside share rows, same transaction, SQLite and Postgres; subject = `OwnerRef`-level subject nessa-conversation has; one mapping to `ShareSubject` in the gateway | nessa-conversation store |
| Proof of the window key | `VisitorProof`, per-connection nonce | nessa-gateway `product::visitor` |
| Window private key | the window (WebCrypto) | desktop |

Track G (`GuestRoster`, `guest_call`, unlink, its share rows, the closure
reader) is unchanged in PR 1, and a visitor reaches none of it (VISIT-008).
A session's kind is minted only with its proof: `AuthenticatedSession`'s
visitor constructor takes a `VerifiedStatement` of kind `VisitorSession`,
which only `org_statement::open` makes. `reserved_credential_id` and
`owner_phone_purpose` reserve `visitor:` beside `guest:`.

## 2. Statement

`StatementKind::VisitorSession` (`"visitor-session"`, life ≤
`MAX_SESSION_LIFE_MS`) beside ENT-1c-ii-b's `EnterpriseCall` (second to land
rebases). Body `{ person, window_key, toward, enterprise, view_revision,
registry_revision, groups }`, nessa-auth bounds as `GuestSession` (person and
groups qualify under the signer). nessa-auth's `open_visitor(verified, keys,
proved_key)` checks proof only: kind, signer key ∈ `keys`, `window_key ==
proved_key`. Expiry is `VisitorFacts.current` alone.

`HeldStatements` (nessa-enterprise, its owner) changes: per (signer, person)
it keeps the newest registry revision, its groups and its `issued_at`; a
statement is older only when its registry revision is lower (equal is
accepted); an entry is dropped at `issued_at + MAX_SESSION_LIFE_MS +
CLOCK_SKEW_MS`; `(registry_revision, issued_at)` orders only one window's
refresh chain (`VisitorWindows`). Contracts §2 gets the same wording.

## 3. Home side: `visitor.statement { toward, windowKey }` (A)

One handler in A's gateway: read `reaching(caller)` from a registry snapshot
(no write; the registry revision is the one read, so statements for an
unchanged membership share it), read the held view once, `vouch_facts` +
`effective_rule` + the caller's `SessionKind` + a named grant action
`visitor.statement` through `admit_action`. Only the owner's desktop window
credential carries that action (`windows.rs` adds it to the window grant set
it mints from the owner's session; the phone pairing grant set and app grants
do not), with a permit in `policies.cedar`; alpha stores reset, so no
migration. A time is read once before the journal append and used as the
statement's `issued_at`. Cedar `visitor.vouch`, forbids in this order, each firing only
when the earlier facts hold: `not_person_session`, `grant_missing`,
`view_too_old`, `target_not_joined`, `not_active_member`, `sharing_in_off`,
`target_has_no_origin`. Append the vouch record (issued or refused, `@id`,
view revision, registry revision, window key, toward, until). Seal. Answer
`{ statement, untilMs, origin }`.

## 4. Direct dial

Served only by the lease holder (standbys relay, as every product socket).
`GET /visitor/session` on B's `ServedOrigin`; the origin in the proof comes
from the one `ServedOrigin` config value.

1. B: `{ kind: challenge, nonce }`, 32 random bytes in connection state.
   30 s to prove; unproved connections capped globally and per source.
2. Window: `visitor.prove { windowKey, subject, offerRevision, signature }`
   over `"nessa-visitor-dial/v1" ‖ u16 len ‖ origin ‖ nonce ‖ subject ‖
   offerRevision u64 BE`, where `subject` is `0x01 ‖ u16 len ‖ person` or
   `0x02 ‖ u16 len ‖ organization ‖ u16 len ‖ group` (vectors in Rust and TS).
3. `session.authenticate { credential }` with the sealed statement;
   credential id `visitor:<window key>.<generation>`; kind `Visitor`.

Window key: one non-extractable Ed25519 WebCrypto key per window; a
desktop-verification probe checks WKWebView, WebView2, WebKitGTK; fallback a
per-window host key of the same type. `@nessa/client` `visitorDial`.

## 5. Admission and refresh (B, `VisitorRoster::transact`)

One view snapshot → `keys_of` → `open_visitor` → `VisitorClaim::try_from` →
facts → Cedar `visitor.admit`, ordered forbids (each fires only when all
earlier facts hold, so exactly one `@id` fires): `other_enterprise`,
`not_sibling`, `not_member_of_signer`, `not_toward_here`, `expired`,
`view_too_old`, `signer_sharing_in_off`, `sharing_out_off`, `no_offer`,
`withdrawn_since_dial` (mark ≥ dialed), `dial_ahead` (dialed > revision),
`subject_not_reaching`, `older_statement`, `roster_warming`. Refresh uses
the same set plus `other_key`, `other_person`, `not_newer_in_window` as
facts, so every refusal is a Cedar `@id`. Hold a new
per-window session; record `newest` in `HeldStatements` by registry revision
(equal is accepted); journal.

Dial offer test: `live ∧ mark < dialed ≤ revision`. The offer revision rises
when the offer goes from withdrawn (or never made) to live, and when B
re-sends a live offer after a rejoin (the enterprise still holds its marks).
Further shares to a subject already offered leave it alone. A rejoin raise
moves no mark, so sessions and dials at the older revision still pass.
`VisitorConnection`'s `StaleDialDropped` is amended to "a dial made before
the last withdrawal never opens" (contract ask 3).

Refresh: `visitor.refresh { statement }` on the visitor socket (not
`guest.refresh`). It first evaluates the held session at its own dialed
revision; failing that, it ends the session with its cause. It never moves
the dialed revision (`RefreshKeepsDial`, `NoRescue`). The statement must have
the same key and person and be newer within this window by
`(registry_revision, issued_at)`, and not older than `newest` across windows.

Restart: the roster is in memory. After start (and after taking the lease) it
appends `RosterStarted` to the journal (an audit read treats every visitor
session entered before it with no end as ended by restart, with a test) and
admits no visitor for `MAX_SESSION_LIFE_MS + CLOCK_SKEW_MS`, refusing
`roster_warming` (`VisitorWindows` `WarmUp`). That is a visitor outage of
about five and a half minutes after a failover, accepted for alpha;
persisting `HeldStatements` in the leader's store is a follow-up issue. `newest` is kept until its
`issued_at + MAX_SESSION_LIFE_MS + CLOCK_SKEW_MS` (`KeepToMaxLife`).

## 6. Offers (B)

`OfferLedger` per subject: revision, live, mark; live while at least one
share to the subject exists; withdraw only when the last goes. PR 1 writers:
eval-control route and tests. Outbox in `EnterpriseLink`: send each change,
retry `busy`/`unreachable`, after a (re)join re-send each live offer at a
raised revision. The window learns the revision from A's view offers; a dial
from a lagging view still opens while `mark < dialed ≤ revision`.

## 7. Standing, gate, sweep

- Fact writers (view apply, offer ledger, B's rule, and the roster itself
  when a newer statement replaces the newest) write, then raise one `watch`
  generation (`WriteThenWake`, `WriteThenRaise`).
- Team reach: the subject reaches the person when it is `Person(p)` or
  `Team{A, g}` with `g` in the groups of the **newest** statement (A's
  registry owns teams; PR 2 must not use the view's `team_members` for
  access: contract ask). End cause `subject_gone` when a newer statement
  drops it.
- Gate: one choke point, `VisitorSocket::admit_frame`, before each request
  and each push frame. It caches the verdict under `(watch generation,
  earliest deadline)`, reading the generation **before** the facts
  (`VisitorGateCache` `GenFirst`), and answers from the cache only while that
  generation is current and the deadline has not passed. Refusal: journal
  `Denied { method, @id }` (the first per session and generation; later ones
  are counted), raise the sweep, never record an end (`GateRecordsNoEnd`).
  The models' rule is "no frame after a change and its raise"; the
  `VisitorSession` rules that say a session ends "in the same step"
  (`SessionEndsWithItsCause`, `StaleViewAdmitsNoVisitor`,
  `NoSessionPastExpiry`) are amended to that wording, since B's view and
  offers are written outside the roster's lock (contract ask 3).
- Sweep, inside `transact`: reads every fact and stores the cause and its
  evidence at read (`CauseFromRead`); `VisitorRoster::release` returns
  `Released` exactly once and the sweep journals it; a socket close racing it
  gets nothing to journal. After every sweep, one timer is re-armed at
  `min(view.issued_at + max_age, earliest until)` from what the sweep read
  (`RearmFromRead`, `RearmAfterSweep`); a timer that fires early just sweeps
  and re-arms. The gate's own deadline check covers expiry between sweeps.
- Newest is not a standing fact: it is checked at admission and refresh. In
  PR 1 groups only decide `subject_not_reaching`, from the newest statement;
  PR 2's typed closure reads the same `HeldStatements` (`NewestGroupsOnly`).
- A visitor-driven turn already running is stopped by the release; B pays
  (rule 12).

## 8. Journal

`SessionKind::Visitor`, `VisitorRecordFacts { signer, person, window_key,
enterprise, statement_view_revision, registry_revision, b_view_revision,
subject, dialed_revision, rule }`. Ended: cause + evidence (B view revision,
or rule revision + admin, or withdrawal revision, or newest statement
revision for `subject_gone`); initiator `None` for age and expiry. New
`SessionEnd` variants added without changing Track G codes. Journal down on
admission: refused `unavailable`, nothing held; on the sweep: the session
ends, the failure is a counter + error log. `unknown_signer` refusals are
rate-limited per source (counter + sampled record).

## 9. Rules and evidence (feature file updated in this PR)

- VISIT-005 order text replaced by the §5 list; `prop_visit005_one_rule_fires`
  asserts exactly one `@id` and which, over the whole small domain.
- VISIT-006 required scenarios (`spec_visit006_*`): `visitor-opens-session`,
  `offer-withdrawn-closes`, `new-share-keeps-session`, `home-leaves-closes`,
  `sharing-in-off-closes`, `sharing-out-off-closes`, `view-ages-closes`,
  `subject-gone-closes`, `statement-refreshed-before-expiry`, `two-windows`,
  `replayed-older-statement-refused`, `restart-warms-up`.
  `visitor-opens-shared-chat` moves to PR 2.
- VISIT-007: `admission_journaled`, `refusal_journaled`, `denied_journaled`,
  `end_journaled`, `journal_down_on_admission`, `journal_down_on_sweep`,
  `vouch_journaled`.
- VISIT-008: `guest-share-bridge-lifecycle` story, `unlink_leaves_visitors`,
  `visitor_reaches_only_visitor_methods` (every other product method answers
  `forbidden` to a visitor).
- VISIT-009 [test]: `prop_visit009_dial_proof_bound`.
- VISIT-010 [model]: `VisitorEndRace`. VISIT-011 [model]: `VisitorWindows`.
  VISIT-012 [model]: `VisitorAgeTimer`. VISIT-014 [model]: `VisitorGateCache`.
- VISIT-013 [test]: `kind_sites_exhaustive`: every `SessionKind` match site
  has a visitor arm (compiler) and `visitor_never_takes_person_or_guest_path`
  per site.
- `visitor-session.md` `NewestStatementWins` amended to "no admission or
  refresh older than the newest; calls use the newest groups".

## 10. Eval

Story `visitor-session-lifecycle` on ENT-8's `enterprise()` + `secondOrg`
(seeded, mock agent), offers through the eval-control route: dial, call,
second window, new share keeps it, replay refused, withdraw closes, sharing
off closes, A leaves closes. Stress steps needing a shared chat are PR 2's.

## 11. Contract asks (lead thread)

1. §7 `visitor.statement` answer + refusals; `visitor.refresh`.
2. §6 dial: route, challenge, `visitor.prove` with subject, bytes, 30 s,
   lease holder only.
3. §2 newest: across windows by registry revision; within a window by
   `(registry_revision, issued_at)`; kept to `issued_at + max life + skew`;
   warm-up after restart; A signs the revision it read (no write per vouch);
   rule 16 wording.
4. §4 visitor policies in nessa-enterprise `infrastructure/cedar` on entity
   `Visitor`, ordered forbids; vouch needs a person session and grant
   `visitor.statement`; context adds offer and reach facts.
5. §1 rows: Visitor session → `VisitorRoster`; session kind is carried by
   `AuthenticatedSession`; offers → `OfferLedger` beside share rows;
   revision rises on withdrawn→live and on a rejoin re-send.
6. Team reach from the newest statement's groups, never `team_members`.
8. `VisitorSession`/`VisitorConnection` rule wording: "no frame after a change
   and its raise; the sweep releases"; `StaleDialDropped` as above.
9. PR 1 visitor method set (`visitor.refresh`, `visitor.hangUp`,
   `visitor.status`); the typed access subject moves to PR 2.
7. `SessionEnd` visitor causes; `SessionKind::Visitor` record shape.

## 12. Lane (P2-0 PR first)

Creates: `crates/nessa-gateway/src/enterprise/visitor/`,
`crates/nessa-gateway/src/product/visitor.rs`,
`crates/nessa-enterprise/src/infrastructure/cedar/visitor*`,
`crates/nessa-conversation/src/infrastructure/store/offer_ledger.rs` (+
Postgres), the three state pages, TLA and probes, the eval story.
Modifies: nessa-auth `org_statement.rs`, `adapters/org_statement.rs`,
`application/session.rs` (kind), `session/journal.rs`; nessa-enterprise
`domain/visitor.rs`; nessa-gateway `enterprise/application.rs`,
`product/{socket,state,guest,issues,read_access,session_refresh,session_journal,enterprise}.rs`;
nessa-server `composition/local_auth.rs` and `native_pairing.rs` (the
statement signer is loaded from the gateway identity whether or not native
pairing is on, and the link and visitor routes hang off it);
nessa-auth `registry.rs` (`reserved_credential_id`), `owner_phone_purpose.rs`,
`policies.cedar`; nessa-gateway `windows.rs` (window grant set); protocol schema; the feature file;
`visitor-session.md`. ENT-3 edits nessa-auth session files too: this PR
rebases on ENT-3.

## Open before code (check of rev 4, `ent-4-pr1-review-4.md`)

Work paused here at Saurav's request (2026-12-18 03:29Z) before any code.
Rev 4 removes round 3's blocker only with these three fixes, to fold in first:

1. **Blocker: the visitor gets its own connection loop.** `product::visitor`
   serves `/visitor/session` after `visitor.prove` and never calls
   `serve_authenticated` (which opens vault, issue slot pages, workspace
   windows, `browser.agent` pushes and terminals for any principal,
   `socket.rs:1230-1360`). `receive_authentication` on `/` and native routes
   refuses a `visitor-session` statement; visitor arms in the shared loop only
   refuse. Tests `visitor_socket_opens_no_shared_resource`,
   `visitor_statement_refused_on_product_and_native_routes`.
2. **Major: PR 1's offer ledger has no share rows to count.** In PR 1 the eval
   route writes the ledger directly with its own subject type (person, or
   organization + group; `OwnerRef` has no organization). The "live while a
   share exists" rule, the shared transaction and `new-share-keeps-session`
   move to PR 2.
3. **Major: a desktop window authenticates as `surface:nessa-panel`, not the
   person** (`registry/windows.rs:37-56`, `:146-153`). Decide how
   `visitor.statement` names the person it vouches for from a panel window
   (and the browser-session path), and add the grant tests with a panel
   provisioned (`desktop_window_vouches`, phone, app, guest refused).

Minors to fold in are listed in `ent-4-pr1-review-4.md` (rule wording in
`visitor-session.md`/`visitor-connection.md` and their TLA invariants, one
`SessionKind` enum, `visitor.call` full forbid list, `issued_at` read inside
the snapshot, eval call method, Rejoin note in `VisitorEndRace`, named tests).
Contract asks in §11 are not yet sent to the lead thread.

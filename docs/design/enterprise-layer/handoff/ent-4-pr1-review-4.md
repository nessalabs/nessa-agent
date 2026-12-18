# ENT-4 PR 1 plan (rev 4): adversarial review, round 4

Reviewed: `ent-4-pr1-plan.md` rev 4 against `ent-4-pr1-review-3.md`, the four
models in `ent-4-models/`, and the code the plan names in nessa-agent at
`f1ff0335`. I did not edit the repository.

**Summary: 1 blocker, 2 major, 8 minor.** The re-scope is the right structural
move. It removes round 3's blocker, but only if a visitor never enters the
shared product connection loop, and the plan does not say that (blocker 1).

## Model runs

TLC 1.7.4, run on temp copies. I checked each invariant on its own under each
control, and set each witness as `Witness`.

| Model | Base | Control set FALSE → what breaks | Witnesses (all reachable) |
|---|---|---|---|
| VisitorEndRace (771 distinct states) | all hold | WriteThenWake → NoSessionPastSweep + NoRescue; SweepLocked → NoSessionPastSweep + NoRescue; GateCalls → NoActOnRemovedFact; GatePushes → NoActOnRemovedFact; GateRecordsNoEnd → EndedOnce; RefreshKeepsDial → NoRescue; CauseFromRead → RecordedCauseWasRead | NoOfferEnd, NoViewEnd, NoDenied, NoCloseWhileSwept, NoDialAfterRemade |
| VisitorWindows (481) | all hold | KeepNewest → NewestSurvivesEnd + NewestGroupsOnly + DropsOlder; KeepToMaxLife → same three; WarmUp → NewestGroupsOnly + DropsOlder; RefuseOlder → DropsOlder; PersonGroups → NewestGroupsOnly; PerWindow → WindowsIndependent | NotBothLive, NoSameRevisionPair, NoAdmitAfterRestart, NoOlderLiveBesideNewer |
| VisitorAgeTimer (107; PROPERTY run without `-deadlock`) | all hold, including `EndsInTime` | RearmAfterSweep → NoSessionPastDeadline + EndsInTime; RearmFromRead → NoSessionPastDeadline + EndsInTime | NoEarlyFire, NoAgedEnd, NoExpiredEnd |
| VisitorGateCache (55) | all hold | GenFirst → NoFrameAfterRaise; WriteThenRaise → NoFrameAfterRaise; CacheByGen → NoFrameAfterRaise | NoDenied, NoCachedAfterChange |

Every control breaks its claimed rule. Where a control also breaks other
rules, the extra breaks are the same ones round 3 judged to follow from it:
NoRescue is the offer half of NoSessionPastSweep, and losing `newest` breaks
everything that reads it. Every model stays under 2000 states. The largest is
771.

## Round 3 closure

| R3 | Status | Evidence |
|---|---|---|
| B1 kind does not reach the ports | **Fixed by re-scope, on one condition** | Plan §"Round 3 and the re-scope": the PR 1 method set is `visitor.refresh/hangUp/status`, and the typed subject moves to PR 2. The condition is that the visitor never enters `serve_authenticated` (new blocker 1). |
| M1 HeldStatements order and groups | Fixed in the text | §2 keeps (revision, groups, issued_at); equal revisions are accepted; the chain per window is separate; contracts §2 is reworded; §12 lists `domain/visitor.rs`. Today's code (`visitor.rs:21-45`, `:95-97`) still orders by `(rev, issued_at)`, as expected. Neither the `visitor_facts.newest` change nor `prop_newest_equal_revision_accepted` is named (minor 8). |
| M2 a newer statement does not wake | Partly | §7 now lists "the roster itself" as a fact writer. VISIT-006 has `subject-gone-closes`. VisitorWindows still has no team subject and no sweep, so "admission does not wake" has no control (minor 6). |
| M3 gate cache unmodelled | Fixed | §7 reads the generation before the facts. `VisitorGateCache` has `GenFirst` and `CacheByGen`, and both break `NoFrameAfterRaise`. |
| M4 specs contradict models | Partly | §7 amends SessionEndsWithItsCause, StaleViewAdmitsNoVisitor and NoSessionPastExpiry, and §5 amends StaleDialDropped and settles rejoin as a live→live raise. Still missing: `SetOutOff`, the text of VISIT-003 and VISIT-004, the TLA invariants (`VisitorSession.tla:334` `SessionEndsWithItsCause == ~late`, `VisitorConnection.tla:189`), and `visitor-connection.md` in §12 (minor 1). |
| M5 vouch grant issuer | Partly | §3 names `windows.rs` and `policies.cedar`, and says pairing and app grants do not carry the grant. The window credential's principal is wrong (major 2). The four tests from round 3 are not listed. |
| M6 `principal_in_use` race | Moved to PR 2 | This is sound only if blocker 1 is fixed. The shared loop keys per-principal resources by `(org, principal)`, so a string collision with a guest still matters there. |
| m1 who mints the kind | Partly | The constructor takes a `VerifiedStatement`. `open` makes that before Cedar decides, so any gateway code holding one can mint a visitor session without admission. The plan also does not say whether `journal::SessionKind` (`journal.rs:8`) is the one moved, or whether a second enum is added (minor 2). |
| m2 prefix sites | Partly | `reserved_credential_id` is fixed. For `owner_phone_purpose`, the plan says "reserve `visitor:`", which is still a prefix test, not a match on the kind (minor 3). |
| m3 refusals outside Cedar | Mostly | Refresh facts and `roster_warming` are now forbids. `visitor.call` names only its first forbid (minor 3). |
| m4 signer source | Mostly | §12 loads it from the gateway identity, with or without native pairing. No composition test is named. |
| m5 clock and seal order | Partly | §3 reads the time "once before the journal append", which is still after the snapshot read. The skew assumption is not in VISIT-011 (minor 4). |
| m6 restart marker | Fixed | §5 `RosterStarted`, with a reader test. |
| m7 denial per frame | Fixed | §7: the first denial per (session, generation) is journaled; later ones are counted. |
| m8 subject encoding | Fixed | §4 gives the tagged, length-prefixed encoding. No vector for Person/Team confusion is named (minor 8). |
| m9 warm-up outage | Fixed | §5 accepts it for alpha and names the follow-up issue. |
| m10 model gaps | Partly | `EndsInTime` removes the vacuity. Journal failure is still not modelled, and VisitorWindows has no refresh chain or team (minor 6). |

## Blocker

### 1. Blocker: the plan does not say which connection loop serves a visitor, and the shared loop opens conversation, vault, terminal and window resources before any frame is admitted.

The re-scope stands on one claim: "a PR 1 visitor session reaches no
content". The evidence the plan gives for it is a check on each request:
Cedar `visitor.call` with `not_visitor_method` first, and a test that calls
every other method. Neither covers what the shared loop does on its own.

- `socket.rs:143-162`: once `sign_in` returns `SignedIn::Session`, the loop
  goes to `serve_authenticated`. Today a guest arrives there the same way:
  `Entered::Guest`, `:248`. Before reading any frame, `serve_authenticated`
  (`:1230-1360`) does all of the following:
  - `ConnectionVault::attach` opens a vault session for
    `Caller { principal, credential }` (`vault.rs:32-49`);
  - `issues::attach_slot_pages` attaches nessa-issues;
  - `conversations.workspace_windows().open(org, principal)` opens a
    nessa-conversation port keyed by principal, and `workspace.command`
    pushes follow;
  - `subscribe_browser_agent()` sends `browser.agent` push frames from a feed
    shared across the whole gateway (`:1887-1951`). It has no `is_guest`
    filter;
  - `terminals.hub.connect(owner{org, principal})` connects the terminal hub.

  Only review notices and pairing are filtered (`:1299`, `:1332`).
- §12 modifies `socket.rs`, `read_access.rs`, `issues.rs`, `state.rs` and
  `session_refresh.rs`. These are the `is_guest` sites of the shared loop, and
  editing them suggests the visitor goes through that loop. "The socket
  routes `SessionKind::Visitor` only there" can be read as a filter on each
  request.
- `receive_authentication` (`:390-527`) is shared by `/` (`BearerProof`) and
  native device connections. If the visitor arm is added there, as
  `enter_guest` was (`:488`), a `visitor-session` statement could be
  presented on a route that never ran `visitor.prove`: no origin, nonce or
  subject binding.
- Pushes in this loop are sent from the forward tasks, not through
  `admit_frame`. So the gate does not cover them either.

Consequence:

- A visitor on B would hold a vault session and a terminal hub link, and get
  B's browser-agent frames.
- It would share B's workspace-window set and terminal owner with any Track G
  guest whose qualified principal is the same string. That is round 3's
  major 6 coming back through a path that PR 2's typed subject does not touch.
- `visitor_reaches_only_visitor_methods` would still pass.

Fix, in one paragraph of §4 and two tests:

- `product::visitor` runs its own connection loop. It is reached only from
  `GET /visitor/session` after `visitor.prove`. It never returns
  `SignedIn::Session` and never calls `serve_authenticated`. Pushes go only
  through `VisitorSocket::admit_frame`.
- `receive_authentication` on every other route refuses a `visitor-session`
  statement as `unauthorized`.
- In the shared loop, each `SessionKind` match gets a `Visitor =>
  unreachable-deny` arm, not an arm that serves anything.
- Tests:
  - `visitor_socket_opens_no_shared_resource`: with fakes, assert no
    `workspace_windows().open`, no vault session, no terminal connect, no
    slot pages, and no `browser.agent` frame;
  - `visitor_statement_refused_on_product_and_native_routes`.

## Major

### 1. Major: PR 1's offer ledger depends on share rows that only PR 2 can write.

- §6: an offer is "live while at least one share to the subject exists;
  withdraw only when the last goes". §1 writes the ledger "beside share rows,
  same transaction".
- §0 says cross-org share subjects are PR 2's. Today's share rows are Track G
  rows (`resource_shares.rs:132`), which a visitor must never match.
- So in PR 1 the eval-control route either:
  - writes Track G share rows to drive offers, which conflates the two
    tracks; or
  - writes ledger entries directly, in which case the share-count rule and
    the shared transaction go untested.
- Untestable in PR 1 as written:
  - VISIT-006 `new-share-keeps-session`;
  - eval step "new share keeps it";
  - "further shares to a subject already offered leave it alone" (§5).
- The ledger subject is called "`OwnerRef`-level". `OwnerRef`
  (`nessa-auth/src/domain/owner.rs:31`) is `Person(PrincipalId) |
  Group(GroupId)`, with no organization, so `Team{A, g}` needs `Owner` (org
  + ref). The plan does not name which.

Fix:

- State that in PR 1 the eval route calls `OfferLedger::{offer, withdraw}`
  directly, on a subject typed as `ShareSubject`'s two shapes. Name the
  stored type exactly.
- Move the share-count rule, the shared transaction, and
  `new-share-keeps-session` to PR 2, with the production writer. Or keep the
  scenario, but as "a second offer write at the same subject leaves the
  revision alone", which PR 1 can test.

### 2. Major: a desktop window credential's principal is the panel surface, not the person, so the vouch has no person to vouch for.

- `registry/windows.rs:37-56`: `catalogue_membership` returns the
  `surface:nessa-panel` membership (`registry.rs:389`) whenever one exists.
- `:146-153`: window credentials are issued to that principal, with
  `window_grants` copied from it.
- `:104`: `check_window` refuses unless the requested grants equal that copy.
- So the session for a desktop window is `Entered::Person` (`socket.rs:510`)
  with principal `surface:nessa-panel`. §3's `reaching(caller)` and
  `not_active_member` then find no enterprise person. The result is either
  every desktop vouch refused, or `not_person_session` letting a surface
  principal through.
- Adding `visitor.statement` in `window_grants` also changes what
  `check_window` compares. The plan should say so.

Fix:

- Name the principal the vouch is for, and how the handler gets the person
  from a panel window. For example: the panel membership's owner, read from
  the registry, as ENT-1c's enterprise calls do. If those calls do it
  differently, cite them.
- Make `not_person_session` a fact about the principal, not only the kind.
- Name the browser-session path (`state.browser.session_id`): whether it
  mints the grant or not.
- Add round 3's tests:
  - `owner_phone_refused_grant_missing`;
  - `device_read_refused_grant_missing`;
  - `desktop_window_vouches`, with a panel provisioned;
  - `app_session_refused_not_person_session`.

## Minor

1. **Spec bookkeeping.**
   - Amend `SetOutOff`.
   - Amend the text of VISIT-003 ("ends in the step B applies a view") and
     VISIT-004 ("a dial for an older offer revision opens nothing", which a
     rejoin raise now contradicts).
   - Amend the TLA invariants themselves: `VisitorSession.tla:334` and
     `VisitorConnection.tla:189`. Rewording only the page leaves spec-test
     citing a model that still proves "same step".
   - Add `visitor-connection.md`, `VisitorSession.tla` and
     `VisitorConnection.tla` to §12.
   - Have VISIT-001 and VISIT-003 cite VisitorEndRace, VisitorAgeTimer and
     VisitorGateCache as their refinements.
   - Say "a dial at or below the last withdrawal **B's ledger** recorded".
     After a leave, the enterprise also turns the offer into a mark
     (`contracts.md:205`), and B does not copy that mark.
2. **Minting the kind.** Gate the visitor constructor on Cedar, not on
   holding a `VerifiedStatement`. For example, `OpenedVisitor::admit(self,
   AdmittedBy)`. Also say that `journal::SessionKind` is the enum moved into
   `application::session` and gains `Visitor`, so there is one enum.
3. **Prefixes and forbids.** `owner_phone_purpose` should match on the kind,
   not reserve `visitor:` (`owner_phone_purpose.rs:18-24`). List `visitor.call`'s
   whole ordered forbid set after `not_visitor_method`, for example
   `session_released` and `gate_failed`.
4. **When `issued_at` is read.** The time is read after the snapshot, so two
   concurrent vouches can still carry inverted `(revision, issued_at)`, by up
   to the length of the view read plus Cedar. Read the time with the
   snapshot. Write "A's clock within `CLOCK_SKEW_MS`" into VISIT-011's
   observations.
5. **Running turns.** §7's last bullet ("a visitor-driven turn already
   running is stopped by the release; B pays") has nothing to test in PR 1,
   because a visitor cannot start a turn. Move it to PR 2. Say which method
   the eval story's "call" step uses (`visitor.status`).
6. **Model gaps that remain.**
   - VisitorWindows has no team subject or sweep, so the roster writer has
     no negative control.
   - VisitorEndRace has no `Rejoin` action. The plan argues it is monotone
     (it moves no mark), which is fine, but say so in VISIT-010.
   - Journal failure is still not modelled; §8 states the behaviour.
7. **Two places decide the method set.** The plan has both routing ("only
   there") and Cedar `visitor.call`. Once blocker 1 gives the visitor its own
   loop, say that Cedar is the owner and routing is only structure. Then the
   method test checks Cedar's answer, not the loop's.
8. **Tests not named.**
   - `prop_newest_equal_revision_accepted`, and the `visitor_facts.newest`
     change;
   - a dial vector where Person and Team bytes are confused;
   - the composition test for the signer loaded without native pairing.

## Untestable without PR 2

- Major 1: the share-count rule for offers, the transaction shared with share
  rows, and `new-share-keeps-session`.
- Minor 5: stopping a running turn.

Everything else in PR 1 can be exercised with eval-route offers:

- Team reach and `subject_gone` (offers to `Team{A, g}`, then a newer
  statement);
- the gate;
- the sweep;
- the timer;
- warm-up;
- refresh;
- the journal;
- the method set.

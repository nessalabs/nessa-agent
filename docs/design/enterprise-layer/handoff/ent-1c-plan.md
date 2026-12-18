# ENT-1c plan (rev 2): `nessa enterprise serve`, one caller proof, the served-authority client, invite token, finish-leave, rotate-key audit, eval cutover

Tracking issue: nessalabs/nessa-agent#1884. Base checked: `origin/main` 90565f6f,
with the worktree `/tmp/ent1b2` now at 14894b96 (the commit of
nessa-agent#2341 on top of it). Authority for every shape below:
`docs/design/enterprise-layer/contracts.md`. Anything this plan changes in a
contract lands in that file in the same PR (contracts header rule).

Marks: **[verified]** read in the tree at 14894b96; **[unverified]** inferred or
not run; **[decision]** an open question answered by recommendation (section 6).

Rev 2 folds in an adversarial review of rev 1. Its structural change is
[section 3, Caller proof](#3-caller-proof): one contract for how the served
authority knows who is calling, which D1, D2 and ENT-1c-iii now use. Section 9
maps each review finding to where it is handled.

---

## 1. Findings that shape the split

1. **Dependency cycle [verified].** `nessa-gateway` depends on
   `nessa-enterprise` (`crates/nessa-gateway/Cargo.toml:75`). The gateway's
   `AuthorityFeed`, `AuthorityApply`, `FeedAnswer`, `ApplyAnswer` and
   `BindAnswer` live in `crates/nessa-gateway/src/enterprise/application.rs`
   (lines 27-67). A client in `nessa-enterprise::infrastructure` cannot
   implement them without a cycle. The ports must move to
   `nessa_enterprise::application::ports` (organization side, next to
   `SignedViewCheck`, as contracts §5 already lists them), and the gateway
   imports them. Name clash: `nessa_enterprise::application::BindAnswer`
   already exists (authority side, `authority.rs:13`), so the moved
   organization-side type needs another name. Proposed: `OrgBindAnswer`.
2. **Lane: done by nessa-agent#2341 [verified].** #2341 (`P2-0: ENT-1 consumes
   the organization link and stress harness it changes`) adds only `"ENT-2"`
   and `"ENT-8"` to `ENT-1.consumes` in `docs/design/logical-gateway/phases.json`.
   It deliberately leaves `ENT-1.creates` alone, so
   `crates/nessa-enterprise/src/infrastructure/served/` and
   `crates/nessa-enterprise/src/application/calls.rs` stay unowned. ENT-2d can
   therefore still edit the served client and `calls.rs` in an `ENT-2:` PR
   without a lane failure. Rev 1's proposal to add those paths to `creates` is
   withdrawn. ENT-2 does not consume ENT-1, so ENT-2d is not blocked.
3. **Title regex [verified].** `titlePhase` accepts only `ENT-[0-8]` with an
   optional `a` or `b` (`scripts/architecture/phase-table.mjs:125`). Every
   ENT-1c PR is titled `ENT-1: <summary> (ENT-1c-<n>)`, as #2338 was titled
   `ENT-2: … (ENT-2c)`.
4. **Repeat leave is not `Unchanged` today [verified].** `start_leave` →
   `joined_row` answers `Refusal::NotJoined` for a Leaving row
   (`crates/nessa-enterprise/src/domain/change.rs:648-662`). The gateway hides
   this: `leave_held` refreshes first, and `settled()` maps a refusal back to
   `Leaving` (`nessa-gateway/src/enterprise/application.rs:325-357`). `Leave` or
   `RemoveOrg` on a Leaving row must answer `Unchanged`.
5. **No leave due time in the record [verified].** `OrgRow` has no time for
   Leaving. The only trace is the Leave commit's `AuditEntry.at_ms`. The
   scheduler needs a durable due time, and `decide` needs it as the guard (D4).
6. **Served join cannot work as-is [verified; ENT-2d's to solve].** `join`
   reads `holder`. With `OrgHolder::Unknown` it sets `of_one = None`, so the
   answer is `AcceptanceStale` (`change.rs:584-600`). A real organization's
   enterprise of one lives in its own gateway's `MemoryAuthority`
   (`nessa-server/src/composition/enterprise_link.rs:70`), not in the served
   store. The stand-in hides this by founding each org's of-one inside the
   authority (`eval_authority.rs` `found`). The embedded of-one is also founded
   again at every gateway start and mints person ids through `RandomIds`
   (`nessa-gateway/src/enterprise/infrastructure.rs:126`), so its person ids
   are not stable across restarts. ENT-2d needs a rule for how a joining
   organization's of-one, its org row's keys, and its people's standings reach
   the served store. **Rev 2: the join proof now depends on that rule** (section
   3), because the key that signs a join must be one the served store already
   holds for that of-one.
7. **The join proof is self-certified in rev 1 [verified].** Rev 1 checked the
   join proof under `acceptance.keys`, which the caller supplies, and
   `decide::join` installs exactly those keys as the org row's keys
   (`change.rs:636`, `keys: acceptance.keys.clone()`). Anyone holding a live
   invite id could therefore sign with a key they made up and be installed as
   the organization. Also, rev 1's `acceptance_bytes(&Acceptance)` had no
   request id, so it did not bind the call. Both are replaced by the caller
   proof (section 3).
8. **The org's keys are `OrgRow.keys` [verified].** Rev 1 named
   `OrgEntry.statement_keys`, which does not exist. The record's org row holds
   `keys: OrgKeys` (1 to 4 distinct keys, `domain/publication.rs:29`), and the
   view's `OrgEntry.keys` is its projection (`domain/view.rs:17-24`). An
   enterprise of one holds one `OrgRow` for its organization, with the keys it
   was founded with (`domain/record.rs:274-281`). `OrgHolder::Alone` carries
   `of_one` and `people` but no keys (`change.rs:68-76`).
9. **No client encoder [verified].** `wire.rs` has `decode_request`,
   `encode_response` and `decode_response`, but no `encode_request`. The client
   needs one, checked by decode-back, as the response encoder is.
10. **Workload TLS is private to the gateway [verified].**
    `nessa-gateway/src/leader_relay/infrastructure/tls.rs` (`material`,
    `accepting`, `dialing`, `peer_is_named`) is `pub(super)`. The egress listener
    has its own renewing server (`nessa-model-egress/src/infrastructure/workload_tls.rs`,
    owned by P2-5). Lift the leader-relay helpers into
    `crates/nessa-deployment/src/infrastructure/workload_tls.rs` (unowned), with
    `rustls`, `rustls-webpki` and `tokio-rustls` in
    `crates/nessa-deployment/Cargo.toml` (P2-0, consumed). The egress module
    stays: it renews sandbox certificates, a different job.
11. **Operator commands run with the lease free, and standbys contend for it
    [verified].** `leader::lead_now` is `Wait::No` and fails with "another
    replica leads this deployment" while a replica holds the lease
    (`composition/leader.rs:168-224`). `lead_with(Wait::UntilFree)` stands by
    (`stand_by_for`) and takes the lease when it frees, so a serve standby takes
    the lease as soon as the leader stops. `deployment_command::under_lease` and
    `operator()` → `Initiator::operator(account_name::login())` are the
    existing pattern for operator one-shots.
12. **The world clock is global [verified].** `faults.json` knows `seq`,
    `jitter`, `slowStore` and `flags` (`nessa-eval-control/src/control.rs:91-130`).
    A held view ages because the world moves past it; the authority can no
    longer issue views dated in the past. `authority-fault-hooks.ts:73-80`
    asserts `fresh - old > maxAgeMs` for a view issued old, so ENT-1c-ix rewrites
    that step.
13. **A view's issue time is read before the store read [verified].**
    `EnterpriseFeed::view(org, after, now_ms)` takes `now_ms` from its caller,
    and both stores stamp the view with it (`infrastructure/memory.rs:175-192`,
    `infrastructure/sql/mod.rs:410-430`). `InProcessFeed` reads the clock, then
    calls `view` (`nessa-gateway/src/enterprise/infrastructure.rs:36-47`).
    `AuthoritySigner::sign_view` takes no epoch and checks no lease
    (`infrastructure/signer/authority.rs:55-62`). So a deposed or paused replica
    can sign a view it read earlier, at any later time. The view's
    `issuedAtMs` is still the time before its read, which ENT-1c-i relies on.
14. **The holder's freshness has no skew allowance [verified].** `fresh` is
    `now - issued_at <= max_age` with a saturating subtraction
    (`domain/view.rs:520-522`): a view stamped ahead of the holder's clock stays
    fresh until the holder's clock reaches `issued_at + max_age`.
    `CLOCK_SKEW_MS = 30 s` (`nessa-auth/src/domain/org_statement.rs:6`) is the
    tolerance between an issuer's and a checker's clock.
15. **Refusals are audited [verified].** `Authority::apply` records a refusal
    as `AuditOutcome::Refused(refusal)` (`domain/audit.rs:22,70`). A loop that
    calls `decide` until it stops refusing appends one entry per try.
16. **`InProcessApply` answers by where the failure happened [verified].**
    `holder()` maps `holder_of → None` to `Refused(NotJoined)` and a read error
    to `Unreachable`. After a holder is found, `StoreAnswer::UnknownEnterprise`
    and `Unavailable` both map to `Unreachable`
    (`nessa-gateway/src/enterprise/infrastructure.rs:69-98`).
17. **The stand-in's HTTP statuses [verified].** `eval_authority.rs` `call`
    answers 400 for an undecodable request, 401 when the actor header is
    missing, 403 for another organization's view, 500 when the response does not
    encode, and 200 otherwise (`eval_authority.rs:472-506`).
18. **No nonce in the OIDC verifier [verified by grep].** Nothing under
    `crates/nessa-auth/src/` checks an ID token `nonce` (the only "nonce" is the
    pairing relay's challenge, `adapters/pairing/tls.rs:112`).
19. **`done` stays false [verified].** ENT-1's stress step is `enterprise-join`.
    `doneViolations` refuses `done: true` while that story is a placeholder, and
    the story needs ENT-2d's join.

---

## 2. PR split and order

```text
#2341 ENT-1c-0 lane (open) ─────────────────────────────────────────────▶ c-v ... and c-ix
c-ii calls ─▶ c-ii-b caller proof ─▶ c-iii wire + check ─▶ c-iv invite token ─▶ c-v client ─▶ c-vi serve ─┬─▶ c-vii finisher ──┐
                                                                                                         └─▶ c-viii rotate-key ┤
c-i domain + model ───────────────────────────────────────────────────────────────────────▶ c-vii           ├─▶ c-ix eval cutover
c-iv ───────────────────────────────────────────────────────────────────────────────────────────────────────┘
ENT-2d (other thread) needs c-ii-b, c-iv and c-v
```

| PR | Title | Depends on | Size (est.) [unverified] |
|---|---|---|---|
| ENT-1c-0 | nessa-agent#2341 `P2-0: ENT-1 consumes the organization link and stress harness it changes` | — | `phases.json` `consumes` only |
| ENT-1c-i | `ENT-1: a leave finishes once no Joined view can still be fresh; a repeat leave is unchanged (ENT-1c-i)` | — | domain + codec + model |
| ENT-1c-ii | `ENT-1: authority calls move out of the eval stand-in (ENT-1c-ii)` | — | application refactor |
| ENT-1c-ii-b | `ENT-1: one caller proof binds channel, authority, organization, request and intent (ENT-1c-ii-b)` | ii | contracts §6, domain type, model, nessa-auth kind |
| ENT-1c-iii | `ENT-1: the enterprise wire carries the caller proof and serve checks it (ENT-1c-iii)` | ii-b | wire, schema, vectors, `CallerCheck`, OIDC nonce |
| ENT-1c-iv | `ENT-1: enterprise invite token and TLS root pins (ENT-1c-iv)` | ii-b, iii | contracts §2/§10, codec, vectors, `AuthorityCalls` address input |
| ENT-1c-v | `ENT-1: ServedAuthority client, the organization ports and the join port (ENT-1c-v)` | 0, iv | client + port move + shared TLS |
| ENT-1c-vi | `ENT-1: nessa enterprise serve and found (ENT-1c-vi)` | iv, v (tests dial with it) | composition + server |
| ENT-1c-vii | `ENT-1: serve finishes leaves when they are due (ENT-1c-vii)` | i, vi | scheduler |
| ENT-1c-viii | `ENT-1: nessa enterprise rotate-key records each rotation (ENT-1c-viii)` | vi | authority audit + command + model |
| ENT-1c-ix | `ENT-1: the eval world runs nessa enterprise serve; the stand-in is deleted (ENT-1c-ix)` | 0, iv, vi, vii, viii | eval |

Why this order:
- ii-b comes before every PR that authenticates or dials, because D1, D2 and
  the join all check one proof. It needs ii only for the `Call` and
  `AdminChange` vocabulary in `application/calls.rs`, which the intent hash
  covers.
- iv depends on iii because both edit `wire.rs` and the generator; serialising
  them avoids a conflicting regeneration of `protocol/enterprise/v1.json`. iv
  defines `InviteToken` and makes `AuthorityAddress` (defined in ii-b) an input
  of `AuthorityCalls`, so the invite answer can carry it.
- v depends on iv: the client is built from an `AuthorityAddress` and pins
  from `InviteToken::pins()`, and it follows the view's TLS root pins (iv).
- i and ii can be reviewed in parallel with each other and with #2341. vii and
  viii can run in parallel once vi merges.

Every PR is titled `ENT-1:` except ENT-1c-0 (finding 3). If two PRs land in a
different order than this table, renumber feature rules at merge (section 5).

### The lane PR, ENT-1c-0 = nessa-agent#2341

#2341 exists. It adds `"ENT-2"` and `"ENT-8"` to `ENT-1.consumes` and nothing
else: ENT-1c-v moves the ports out of `crates/nessa-gateway/src/enterprise/`
(created by ENT-2), and ENT-1c-ix rewrites `verification/eval/src/enterprise.ts`
(created by ENT-8). It leaves `ENT-1.creates` alone on purpose, so ENT-2d can
edit `infrastructure/served/client.rs` and `application/calls.rs` too (finding
2). `stress` (`enterprise-join`) and `done: false` are unchanged (finding 19).
Because `laneTable` reads the table from the PR base (`phase-table.mjs:450`),
v and ix open only after #2341 merges.

Paths ENT-1c touches that have no owner (lane-free) [verified with `ownerOf` in
rev 1]: `crates/nessa-server/src/composition/enterprise_link.rs`,
`crates/nessa-gateway/src/cli/entrypoint/{arguments,mod}.rs`,
`crates/nessa-auth/src/domain/org_statement.rs` and
`crates/nessa-auth/src/adapters/org_statement.rs`, `crates/nessa-eval-control/`,
`verification/eval/src/{capabilities,gateway-env}.ts`, the enterprise stories,
`scripts/state-docs/probes/*.mjs`, `crates/nessa-gateway/src/leader_relay/`,
`crates/nessa-deployment/src/infrastructure/`, and (because #2341 leaves
`creates` untouched) `crates/nessa-enterprise/src/infrastructure/served/` and
`application/calls.rs`. Owned paths ENT-1 consumes: `composition/root.rs`
(P2-2), `nessa-deployment/Cargo.toml` (P2-0), and everything under
`crates/nessa-enterprise/`, `docs/design/enterprise-layer/`,
`design/features/enterprise/` and `docs/state/{services,tla/services}/enterprise/`
(ENT-0). **[unverified]** the owner of `crates/nessa-auth/src/adapters/oidc*`
(ENT-1c-iii adds the nonce check there); run `ownerOf` before iii opens.

Other constraints on every ENT-1c PR:
- **Never `.github/workflows/store-contract.yml`.** Postgres serve tests run in
  the crate's existing job (`local-auth.yml` `conversation-checks`). No new
  workflow job (CODING_STANDARDS "Adding a check to CI").
- **No prose comments in source files** (CODING_STANDARDS "Source comments").
  No `#[allow]` and no `eslint.config.js` entry for the clock or process lints.
  Serve reads time only through `nessa_timer::clock`.
- Every PR runs the nessa-docs review of the pages it touches and advances only
  those pages' `sourceRevision` (AGENTS.md "Completing code changes").
  Authority review, then local review, then Codex review, per the standards.

---

## 3. Caller proof

One contract, in contracts §6, says how the served authority knows who calls
it. Rev 1 had three partial answers (an org statement over the request, a
separate acceptance proof, and an ID token on its own). Each could be lifted
from where it was made and used somewhere else. The caller proof binds every
fact the authority acts on into one signed claim, and the authority rebuilds
that claim from what it observed itself, so a proof is good only for the exact
connection, authority, organization, request and admin change it was made for.

### The claim

`CallerProof` (owner type: `crates/nessa-enterprise/src/domain/caller_proof.rs`):

| Field | Value | Who supplies it at the check |
|---|---|---|
| `channel` | SHA-256 of the SubjectPublicKeyInfo of the client leaf certificate presented on this TLS connection | serve, from the verified peer chain of the connection the frame arrived on |
| `audience` | the authority's `HttpOrigin` (`AuthorityAddress.origin`, also in the invite token) | serve, from its own `NESSA_ENTERPRISE_PUBLIC_ORIGIN` |
| `organization` | the organization that acts (for a join: the joining organization) | the org statement envelope (`OrgStatement::organization()`) |
| `request` | SHA-256 of the canonical request bytes `{ id, method, params }` (the frame without `proof`) | serve, from the decoded frame |
| `issuedAtMs` | the statement's issue time | the statement envelope (`issued_at_ms`) |
| `nonce` | 16 random bytes, made per call | the frame's `proof.nonce` |
| `intent` | for `enterprise.admin` only: SHA-256 of the canonical bytes of `change` followed by `expectedRevision` (8 bytes, big-endian); absent otherwise | serve, from the decoded `admin` params |

`caller_proof_bytes(&CallerProof)` is the canonical encoding (the view's
canonical encoder, domain tag `nessa-enterprise-caller/v1` as its first field),
and `CallerProof::claim() = SHA-256(caller_proof_bytes)`.

### The carrier

The claim is signed with an organization key, through the existing org
statement envelope, so the org's keys keep one signing path with domain
separation by kind (`StatementSigner::sign(kind, body)`,
`nessa-auth/src/adapters/org_statement.rs:21-24`):
- nessa-auth gains `StatementKind::EnterpriseCall` with body
  `EnterpriseCall { claim: [u8; 32] }` and a lifetime of at most 60 s
  (`MAX_CALL_LIFE_MS`). nessa-auth knows nothing of the fields behind the
  claim; it only carries 32 bytes. Coordinate with ENT-4, which adds
  `VisitorSession` to the same `StatementKind::ALL` array and match. Both are
  additive; whichever lands second rebases.
- The frame carries `proof: { statement, nonce }` on **every** call, `join`
  included. Join's separate `proof: [u8; 64]` in `Call::Join`
  (`wire.rs:954-964`) is removed, and so are rev 1's `acceptance_bytes` and
  `nessa-enterprise-acceptance/v1`. The acceptance is part of the join's
  `params`, so the request hash covers it, together with the request id. The
  acceptance bytes and the caller proof are therefore one set of bytes (review
  finding 1, second half).
- Organization and issue time are not repeated in the frame; the check reads
  them from the statement envelope and puts them into the rebuilt claim.

### The check (one function, one order)

`CallerProof::expected(observed: Observed, statement: &OrgStatement, nonce)`
builds the claim from what serve observed. Application `CallerCheck`
(ENT-1c-iii) runs:

1. **Channel.** The TLS layer has verified the peer chain against
   `NESSA_ENTERPRISE_CLIENT_ROOTS` and that the leaf names a gateway workload.
   Serve takes the leaf's SPKI hash. No client certificate means no handshake.
2. **Envelope.** Open the statement (nessa-auth), require kind
   `EnterpriseCall`, `statement_current(issued, until, now)`, and
   `until - issued <= MAX_CALL_LIFE_MS`.
3. **Key.** Find the key set that may speak for `statement.organization()`:
   - any call but `join`: `holder_of(organization)` → that record's `OrgRow`
     for the organization, in state Joined or Leaving → `OrgRow.keys`;
   - `join`: `holder_of(acceptance.organization)` must be an enterprise of one
     (`OrgHolder::Alone`) whose id is `acceptance.current_enterprise`; the key
     set is **that of-one record's** `OrgRow.keys`. Never `acceptance.keys`:
     those are what the join installs (review finding 1).
   The statement's signer must be in that set. No holder, or a holder of the
   wrong kind → `unauthenticated`. A store that cannot be read → `unavailable`.
4. **Claim.** `statement.claim == CallerProof::expected(...).claim()`. This is
   where channel, audience, request and intent are compared. A mismatch is
   `unauthenticated`.
5. **Nonce.** `(organization, nonce)` must not have been accepted before in
   this replica's term. The seen set is in memory and drops each entry at
   `until + CLOCK_SKEW_MS`. A change of leader empties it; within the 60 s
   lifetime a replay to the new leader can arrive only over the same channel
   (step 4), and every organization write is idempotent under replay (publish,
   bind, offer and leave answer the same, ENT-1c-i), so the gap re-reads or
   re-answers, and never writes twice.
6. **Admin session.** For `enterprise.admin`, verify the ID token (D2) with
   `nonce == base64url(intent)`, then resolve the person by binding in the
   holding record.

The result is `Caller::Organization(org)` or `Caller::Admin { person, via: org }`.
Whether that caller may then act stays in Cedar (`org.own_link`, `org.bind`,
`enterprise.manage`, `view`): a proven organization A asking for organization
B's view is `forbidden`, not `unauthenticated`.

**The join depends on ENT-2d.** Step 3 needs the served store to hold the
joining organization's enterprise of one, with its org row keys, before the
join call. Today it never does (finding 6). Until ENT-2d decides how an of-one
reaches the served store, the eval build seeds it (D7), and a real
organization's join answers `unauthenticated`. That is the fail-closed answer,
and it is why ENT-2d's rule is a precondition of a real join, not an
optimisation.

### Model `CallerProof`

`docs/state/tla/services/enterprise/CallerProof.{tla,cfg}`, page
`docs/state/services/enterprise/caller-proof.md` (id `enterprise-caller-proof`),
probes `scripts/state-docs/probes/caller-proof.mjs`.

Gate 15 check of existing owners: `VisitorSession` and `VisitorConnection`
own visitor statements between gateways; `EnterpriseOrgSet` owns org states.
None models the authority accepting a gateway's call. The new model owns only
that acceptance and cites `EnterpriseOrgSet` for which keys a row holds; it does
not copy either.

- Actors: two organizations A and B, each with its own key and its own
  gateway channel; a third member workload M with its own channel and no org
  key; two authorities with different audiences; an identity provider issuing
  ID tokens with a nonce; the served store holding A's of-one with A's key.
- The network is hostile: M sees every frame, proof and ID token sent, and can
  resend any of them on its own channel, to either audience, with any params,
  and can make up keys of its own.
- Actions: `MakeCall` (an org signs a proof over its channel and a request),
  `MakeAdminCall` (an admin gets a token with nonce = intent; A relays it),
  `Join` (A signs an acceptance proof, possibly naming new keys), `Relay`
  (M resends or alters anything it saw), `Accept` (the authority runs the
  check in the order above), `NewTerm` (the seen set empties).
- Invariants:
  - `ChannelBound`: every accepted call arrived on the channel its proof names.
  - `AudienceBound`: every accepted call's proof names this authority.
  - `OrganizationBound`: every accepted call acts for an organization whose
    store-held keys signed its proof.
  - `AdminIntentBound`: every accepted admin change is the change, at the
    revision, that its ID token's nonce names.
  - `JoinKeyHeldByStore`: every accepted join was signed by a key the store
    held for the joining organization's of-one before the join.
  - `OnceWithinTerm`: no `(organization, nonce)` is accepted twice in one term.
- Witnesses: an honest call accepted; an honest join accepted; an admin change
  accepted.
- Negative controls (flag → the rule it breaks, with the trace it must show):
  - `CheckChannel == FALSE` → `ChannelBound`: M replays A's proof on its own
    channel (review: replay on another channel).
  - `CheckAudience == FALSE` → `AudienceBound`: a proof made for the other
    authority is accepted here.
  - `KeyFromClaimedOrg == FALSE` (the signer is looked up in any record's keys)
    → `OrganizationBound`: B signs a statement naming A (review: a statement
    made for another organization).
  - `CheckIntent == FALSE` → `AdminIntentBound`: M relays A's admin token
    with a different change (review: an admin token relayed for a different
    change).
  - `JoinKeysFromAcceptance == TRUE` (rev 1's check) → `JoinKeyHeldByStore`: M
    signs a join with its own key listed in `acceptance.keys` (review: a forged
    join proof).
  - `NonceCache == FALSE` → `OnceWithinTerm`.
  Each control's `.cfg` must reach the state that breaks it (M present, two
  audiences, two organizations), and its receipt records the violated invariant
  and the inspected trace.

### Rule

- **ENTORG-027** [model]: The served authority acts only on a caller proof
  that a key the store already holds for the acting organization signed, over
  this connection's client certificate, this authority's origin, this exact
  request, a fresh nonce, and, for an enterprise admin, this exact change at
  this revision. A join is signed by a key of the joining organization's
  current enterprise of one as the store holds it, never by a key the
  acceptance brings.
  Model rules: enterprise-caller-proof#ChannelBound, #AudienceBound,
  #OrganizationBound, #AdminIntentBound, #JoinKeyHeldByStore, #OnceWithinTerm
  Required scenarios (spec tests, ENT-1c-iii): see ENTORG-022.
  Evidence in ii-b: `spec_entorg_027_*` in
  `crates/nessa-enterprise/tests/caller_proof.rs` over the pure claim (each
  field changed alone changes the claim; vectors for the canonical bytes on
  Rust and Node).

---

## 4. The PRs

### ENT-1c-i: the finish-leave due rule and repeat-leave `Unchanged` (domain and model)

**Changes**
- `crates/nessa-enterprise/src/domain/record.rs`: `OrgRow.leave_due_at_ms:
  Option<Milliseconds>`, present only while Leaving and cleared at Left. It is
  the **one owner of the due time**.
- `crates/nessa-enterprise/src/domain/change.rs`:
  - `start_leave` on a Joined row sets Leaving and stamps
    `leave_due_at_ms = facts.now_ms + facts.max_age_ms + LEAVE_MARGIN_MS`,
    with the max age in force at that commit. On a Leaving row it answers
    `Ok(None)` (`Unchanged`) for both `Leave` and `RemoveOrg`, and does not
    re-stamp. A Left row, an unknown org and an enterprise of one keep today's
    refusals.
  - `finish_leave` refuses with the new `Refusal::LeaveNotDue` while
    `facts.now_ms < row.leave_due_at_ms`. It reads no max age.
- `LEAVE_MARGIN_MS = 2 * CLOCK_SKEW_MS`, written as that expression in
  `domain/record.rs` and not retyped. Derivation (goes in contracts §3): let
  every replica and holder clock be within ±S of true time, with
  `CLOCK_SKEW_MS = 2S` bounding any two clocks' disagreement. A Joined view is
  stamped before its read (finding 13), so its stamp ≤ commit + S in true time.
  A holder treats it as fresh until true time ≤ stamp + MaxAge + S
  (finding 14). The due stamp ≥ commit − S + MaxAge + margin, and the finisher
  acts at true time ≥ due − S. So margin ≥ 4S = 2·CLOCK_SKEW_MS. Rev 1's margin
  of one `CLOCK_SKEW_MS` was too small. **[unverified]** that `CLOCK_SKEW_MS` is
  meant as a pairwise bound; if it bounds one clock, the margin is
  `4 * CLOCK_SKEW_MS`, and the model's `S` follows.
- `ChangeFacts` / `StoreFacts` (`application/ports.rs`) carry `max_age_ms`, the
  store's own setting (`MemoryAuthority::new(max_age_ms)`,
  `SqlEnterpriseStore::new(store, max_age_ms)`, `sql/mod.rs:292`). Only the
  Leave/RemoveOrg commit reads it for the due time. The exact plumbing is
  **[unverified]**.
- Contracts §5 states the constraint on changing the setting: views carry their
  own `max_age_ms`, and a due time stamped under a lower setting does not cover
  views issued earlier under a higher one. Lowering the max age therefore needs
  serve stopped for at least the old max age (one sentence in the operator
  notes; no code).
- `Refusal::LeaveNotDue` (`leave_not_due`) goes in `Refusal::ALL`, the wire
  `ErrorCode` set and `scripts/enterprise-protocol/generate.py`; regenerate
  `protocol/enterprise/v1.json` and `vectors.json`.
- `infrastructure/sql/codec.rs`: the stored record gains `leaveDueAtMs`. No
  migration and no version bump (One current contract): nothing is deployed.
- Tests: `tests/decide.rs` `prop_entorg_003`: the oracle gains the repeat-leave
  `Unchanged` row and the `leave_not_due` step, after `org_not_leaving` and
  before `Unchanged`; the walker draws `now_ms` either side of the due time and
  a `max_age_ms` that differs between the Leave and the Finish steps (the due
  time must not move). `tests/handoff.rs` and `tests/authority.rs` get the
  three-store scenarios below.
- Docs: contracts §3 (decide order, repeat leave, due time, margin), §5
  (`StoreFacts`, and the view stamp rule of finding 13 as a port contract: a
  view's `issuedAtMs` is a clock reading taken before the store read it is
  built from), §7 (new refusal). Feature file: new rule and plan line.
- Gate 15 table: add the Leaving → Left orderings (repeat Leave, RemoveOrg
  while Leaving, a view read before the Leave and signed after it, Finish early
  or late, Finish by a deposed replica, Finish after restart) to the contracts
  or decision record before the code.

**Signer and stale reads [decision].** A deposed replica can sign a view it
read before the Leave commit, at any later time, because `sign_view` takes no
epoch (finding 13). Rev 2 **bounds this through the due margin, and does not
fence the signer.** The view's `issuedAtMs` is the clock reading taken before
its read, so however late it is signed, it stops being fresh by
stamp + MaxAge, which the margin covers. A fence in `sign_view` would check the
lease and then sign; a pause between the two lets the stale view out anyway, so
the fence alone could not hold the rule, and with the stamp rule it adds
nothing the rule needs. The stamp rule becomes a contract (§5 above) and a
model step, not an accident of today's code.

**State machine**: the org row's Leaving → Left step, owned by the authority.
Gate 15 check: `EnterpriseOrgSet` (org states, no time, no replicas) and
`OrgLinkLeave` (its `Finish` step assumes `FinishAfterMaxAge`, abstracted as
`Settled`). Neither has replicas, clocks, restarts or view issue. Add one
narrowly scoped model whose guarantee `OrgLinkLeave` cites as its assumption.

- **Model `AuthorityLeaveFinish`**:
  `docs/state/tla/services/enterprise/AuthorityLeaveFinish.{tla,cfg}`. Page:
  `docs/state/services/enterprise/authority-leave-finish.md` (id
  `enterprise-authority-leave-finish`). Probes:
  `scripts/state-docs/probes/authority-leave-finish.mjs`.
  - Actors: two replicas R1 and R2 and one holder H, each clock within ±S of
    true time `t`; a lease with epochs and a store fence (from
    `AuthorityStoreWrite`); one org row; each replica's configured `MaxAge`
    drawn from a set of two values.
  - Actions: `CommitLeave` (stamps `due` from the committing replica's clock and
    its `MaxAge`), `RepeatLeave`, **`ReadView`** (a replica reads the row and
    stamps `issued` from its clock; the read view is pending), **`SignView`**
    (any replica, leading or deposed, releases a pending view at any later
    time), `HolderAccepts` (H takes a released view while fresh by its clock),
    `Tick`, `Lead`/`Depose` (fence rises), `Crash` (schedule and pending reads
    lost), `Rebuild` (a new term reads Leaving rows from the store), `Finish`
    (a replica reads, decides with its own clock, commits under its epoch).
  - Invariants:
    - `NoFreshJoinedAtFinish` (the guarded quantity): when Finish commits, no
      released or pending view that shows the org Joined can still be fresh for
      any holder clock. This replaces rev 1's `NeverBeforeDue`, which compared
      finish time with commit time, the wrong quantity: what must have expired
      is the last Joined view.
    - `FinishedOnce` (one Left transition, one created of-one).
    - `DeposedNeverFinishes`.
    - `RepeatLeaveChangesNothing` (revision and `due` unchanged by a second
      Leave).
  - Liveness `FinishesWhileLed` (weak fairness on Tick and on the leader's
    Finish) is stated separately and not claimed by the finite safety run
    (model-review procedure).
  - Witnesses: a finish after a crash and rebuild; a finish by the second
    leader; a view read before the commit and signed by a deposed replica after
    it, which still expires before Finish.
  - Negative controls (flag → broken rule, and the trace that must show it):
    - `GuardInDecide == FALSE` (only the timer checks) → `NoFreshJoinedAtFinish`,
      via a deposed replica's stale timer.
    - `MarginIs4S == FALSE` (margin 2S, rev 1's value) →
      `NoFreshJoinedAtFinish`: the reading replica fast by S, the committing
      replica slow by S, the finisher fast by S.
    - `StampAtRead == FALSE` (`issued` from the clock at `SignView`) →
      `NoFreshJoinedAtFinish`: a deposed replica reads Joined before the commit
      and signs after the due time.
    - `DueStamped == FALSE` (Finish derives the due time from the finishing
      replica's own `MaxAge`) → `NoFreshJoinedAtFinish`: the committing replica
      has the larger `MaxAge`, the finisher the smaller.
    - `FenceChecked == FALSE` → `DeposedNeverFinishes`.
    - `RepeatUnchanged == FALSE` (a repeat Leave re-stamps `due` and commits) →
      `RepeatLeaveChangesNothing`.
    - `CheckLeaving == FALSE` (Finish does not re-check Leaving at commit) →
      `FinishedOnce`.
    Each control's `.cfg` sets constants large enough for its trace to exist
    (two `MaxAge` values for `DueStamped`; S ≥ 1 tick for the margin and stamp
    controls), and the receipt records the violated invariant and the inspected
    trace. A control that passes is a defect in the model, not a pass.
- `OrgLinkLeave.tla` comment and `org-link-leave.md`: cite
  `enterprise-authority-leave-finish#NoFreshJoinedAtFinish` as the source of
  `FinishAfterMaxAge`. Prose only; the model is unchanged and its receipt is not
  rerun.

**Feature rule (next free number: ENTORG-020; the highest in use is ENTORG-019
[verified by grep in rev 1])**

- **ENTORG-020** [model]: The authority finishes an organization's leave
  once, and only when no view that shows the organization Joined can still be
  fresh: never before the due time stamped at the Leave or RemoveOrg commit
  (that commit's time, plus the maximum age then in force, plus twice the clock
  skew). A replica that lost the lease finishes nothing, and the due time
  survives a restart and a change of leader because the record holds it. A
  second Leave or RemoveOrg while Leaving answers `Unchanged` and writes
  nothing.
  Model rules: enterprise-authority-leave-finish#NoFreshJoinedAtFinish,
  #FinishedOnce, #DeposedNeverFinishes, #RepeatLeaveChangesNothing
  Required scenarios: repeat-leave-unchanged, remove-while-leaving-unchanged,
  finish-before-due-refused, finish-at-due-commits,
  due-kept-when-max-age-changes (memory, sqlite, postgres each:
  `spec_entorg_020_<scenario>_<store>` in `tests/authority.rs`), plus the
  scheduler scenarios added in ENT-1c-vii.
  Evidence: `prop_entorg_003` also covers both new orderings.

**Eval/stress**: none in this PR. The rule's eval story arrives with
ENT-1c-vii and ENT-1c-ix.

---

### ENT-1c-ii: authority calls move out of the eval stand-in (application)

**Changes**
- New `crates/nessa-enterprise/src/application/calls.rs`:
  - `Call`, `AdminChange`, `Answer` and `ErrorCode` move here from
    `infrastructure/wire.rs`; the wire keeps only the codec.
  - `AuthorityCalls { authority: Authority, store: Arc<dyn EnterpriseStore>,
    feed: Arc<dyn EnterpriseFeed>, policy: Arc<dyn EnterprisePolicyEvaluator>,
    signer: Arc<dyn EnterpriseSigner> }` with
    `answer(caller: &Caller, call: Call, now_ms) -> Answer`. `now_ms` is read
    once, before any store read (finding 13). It holds what `eval_authority.rs`
    `answer`, `written`, `holder`, `bind`, `admin_change` and `view` do today:
    - which enterprise holds the caller (`holder_of`): **`unknown_enterprise`
      only when `holder_of` answers none**, and `unavailable` when it cannot be
      read;
    - **after the holder is found, a `StoreAnswer::UnknownEnterprise` (the
      record retired or split between the two reads) answers `unavailable`**,
      as does `StoreAnswer::Unavailable`. The served client's mapping and
      `InProcessApply` then give the same gateway answer for the same store
      answer (finding 16, review finding 9);
    - `busy` when `apply_current` / `Authority::bind` run out of attempts
      (`MAX_ATTEMPTS = 4`);
    - `conflict` for an admin's stale `expectedRevision` (`Authority::apply`,
      no retry);
    - invite ids minted at the authority;
    - signing through `EnterpriseSigner`, where the stand-in sent an all-zero
      signature.
  - `Caller` (`Organization(OrganizationId)` or
    `Admin { person: PersonId, via: OrganizationId, enterprise: EnterpriseId }`;
    as built, the enterprise is explicit because the founder's organization
    sits in its enterprise of one; serve's caller check sets it to the one
    served enterprise) is produced by
    `CallerCheck` (ENT-1c-iii). In this PR the stand-in still builds it from
    `x-nessa-eval-actor`.
- Reading another organization's view becomes a Cedar decision: action `view`
  on `@id("org.own_link")` in `infrastructure/cedar/policies.cedar` and
  `schema.json`, and `EnterprisePolicyEvaluator::may_view(actor, organization,
  record) -> bool`, answering wire `forbidden`.
- `src/bin/eval_authority.rs` shrinks to argument parsing, faults and HTTP, and
  calls `AuthorityCalls`. It exists until ENT-1c-ix.
- Contracts §6: error codes gain `forbidden`; the `unknown_enterprise` versus
  `unavailable` rule above. §10 stand-in paragraph: the 403 sentence is
  replaced.

**State machine**: none. Retries keep today's owner, `Authority::apply_current`.

**Feature rule**
- **ENTORG-021** [property]: Every wire call answers as the authority call it
  stands for. A call acting for an organization goes to the enterprise that
  holds the caller (as built), whatever organization it names;
  `unknown_enterprise` means nothing holds the caller, and a holder that
  disappears before the change commits answers `unavailable`. A write still
  conflicting after the retries answers `busy`. An admin change at a stale
  revision answers `conflict`. A store that cannot be read or written answers
  `unavailable`. A view of another organization answers `forbidden` from Cedar.
  Evidence: `prop_entorg_021` in `crates/nessa-enterprise/tests/calls.rs`
  runs seeded programs of calls against `AuthorityCalls` and a direct oracle
  over `Authority`, on memory, SQLite and Postgres (the `prop_entorg_007`
  shape), and requires the same answers, records and audit.
  Required scenarios: busy-after-retries, stale-admin-conflict,
  unread-store-unavailable, holder-gone-after-lookup-unavailable,
  other-org-view-forbidden.
- Cedar row table: add the `view` rows to the enterprise policy table tests
  [unverified: where the row table lives].

**Eval/stress**: the existing `authority-fault-hooks` and chaos stories run
unchanged against the slimmer stand-in, as the regression evidence.

---

### ENT-1c-ii-b: one caller proof (contracts §6, domain, model)

**Changes**
- Contracts §6: new subsection "Caller proof" with section 3's claim, carrier,
  check order and replay argument. It replaces rev 1's separate statement,
  acceptance proof and bare-session paragraphs before any code reads them.
- `crates/nessa-enterprise/src/domain/caller_proof.rs`: `CallerProof`,
  `Observed { channel, audience, request, intent }`, `CallerProof::expected`,
  `caller_proof_bytes`, `claim()`, `ProofRefused`. Also
  `AuthorityAddress { origin: HttpOrigin, tls_root_sha256: [u8; 32] }` (domain),
  because the audience is its origin; ENT-1c-iv puts it in the token, and
  ENT-1c-v dials it.
- `admin_intent(change: &AdminChange, expected_revision: Revision) -> [u8; 32]`
  in the same file: the single owner of the intent hash, used by serve's check
  and by the relaying side when it asks for an ID token.
- `crates/nessa-auth/src/domain/org_statement.rs`: `StatementKind::EnterpriseCall`
  with body `EnterpriseCall { claim: [u8; 32] }` and `MAX_CALL_LIFE_MS = 60_000`;
  `adapters/org_statement.rs` gets the `Payload` field.
- Generator and vectors: canonical caller-proof bytes and claims (each field
  changed alone, intent present and absent), checked on Rust and Node.
- Model `CallerProof` and its page, probes and receipts (section 3).

**Feature rule**: ENTORG-027 (section 3).

**Eval/stress**: none in this PR; ENT-1c-ix uses the proof on every eval call.

---

### ENT-1c-iii: the enterprise wire carries the caller proof, and serve checks it

**Changes**
- `crates/nessa-enterprise/src/infrastructure/wire.rs` and the generator:
  - The request frame gains `proof: { statement, nonce }`, required on every
    call. `Call::Join` loses its own `proof` field (section 3).
  - `encode_request`, checked by decode-back (finding 9). The canonical request
    bytes for `CallerProof.request` are the frame without `proof`, in the
    canonical encoder; the vectors include them.
  - Bounds: `session` (`MAX_SESSION_BYTES`, 8 KiB, sized for an ID token),
    `statement` (`MAX_STATEMENT_BYTES`, reusing nessa-auth's 16 KiB) and
    `nonce` (16 bytes), each owned by a Rust constant in the bound-owner test.
- New application port `CallerCheck` (`application/ports.rs`):
  `check(observed_channel, frame, now) -> Result<Caller, CallerRefused>`, and
  its adapter `infrastructure/served/caller.rs`, running section 3's six steps
  in that order, with `audience` given at construction (serve's
  `NESSA_ENTERPRISE_PUBLIC_ORIGIN`). The nonce seen set lives in the adapter,
  one per term.
- OIDC nonce: `nessa_auth::adapters::oidc::OidcVerifier` gains an expected
  nonce argument and refuses a token whose `nonce` differs or is missing when
  one is expected (finding 18). Existing callers pass none and are unchanged.
  [unverified: lane owner of that file.]
- New error code `unauthenticated` (proof, statement or session missing, bad,
  expired, replayed, or for another channel, authority, request or change) in
  the wire `ErrorCode` and contracts §6. It is distinct from `forbidden`
  (proven, and Cedar said no).
- Proving who calls stays in Rust (Cedar section, "not policy"); whether they
  may act stays in Cedar.

**State machine**: the acceptance ordering is `CallerProof` (ii-b); this PR
adds its source to the page's `sources:` and advances its checkpoint.

**Feature rule**
- **ENTORG-022**: The served authority acts for an organization only on a
  caller proof that passes ENTORG-027's check, and on an enterprise admin's
  change only with an ID token from the enterprise's sign-in source whose nonce
  is that change's intent. Anything else is refused `unauthenticated` and
  changes nothing.
  Required scenarios: no-proof-refused, proof-for-another-request-refused,
  proof-on-another-channel-refused, proof-for-another-authority-refused,
  proof-expired-refused, proof-unknown-key-refused,
  statement-for-another-org-refused, nonce-replayed-refused,
  join-signed-by-held-of-one-key, join-signed-by-acceptance-key-refused,
  join-without-held-of-one-refused, admin-token-for-other-change-refused,
  admin-session-other-issuer-refused, replayed-write-after-new-term-unchanged.
  Evidence: `spec_entorg_022_*` in `crates/nessa-enterprise/tests/served.rs`
  (caller adapter over the memory store, rcgen leaves for two channels).
  `tests/wire.rs` and `scripts/enterprise-vectors.test.mjs` hold the frame and
  proof vectors on both sides.

**Eval/stress**: none yet. The stand-in ignores proofs until it is deleted;
ENT-1c-ix exercises the real path.

---

### ENT-1c-iv: the invite token and TLS root pins (contracts §2 and §10)

**Changes**
- Contracts §10: subsection "Invite token", with the shape in D3; §6
  `enterprise.admin` `change: invite` answers
  `{ kind: invited, revision, invite, token }` (today the harness digs the
  invite id out of the audit, `eval_authority.rs` `invited`, which a product
  client cannot do).
- `crates/nessa-enterprise/src/domain/invite_token.rs` (pure): shape, bounds,
  `InviteToken::pins(&self) -> PinnedKeys` for the org, and
  `InviteToken::fingerprint(&self) -> Fingerprint`, the one owner of the short
  string both admins compare (D3). `infrastructure/wire.rs`: canonical bytes,
  encode and strict decode. **No signature, no `INVITE_DOMAIN`, no
  `AuthoritySigner::sign_invite`** (D3).
- `AuthorityCalls` gains `address: AuthorityAddress` as a constructor input
  (review finding 8), used by the invite answer to build the token. The same
  `AuthorityAddress.origin` is the `CallerCheck` audience, so serve has one
  origin setting.
- TLS root pin rotation (D3): `EnterpriseView` gains `authorityTlsRoots:
  [sha256]` (1 or 2 entries: current, and next while a rotation is under way),
  signed with the view. Contracts §2 and §6, `view.rs`, the generator, schema and
  vectors.
- Generator, schema (`$defs/inviteToken`) and vectors (a changed byte that still
  parses, an extra key, a key twice, one past each bound, a fingerprint per
  vector).

**Feature rule**
- **ENTORG-023**: An invite token names its enterprise, invite, organization
  name, expiry, the authority's address with the hash of its TLS root, and the
  view key current when it was made. It is not signed: its integrity comes from
  the channel the admins hand it over, checked by a fingerprint of its view key
  and TLS root that both admins' screens show. An organization that reads it
  pins exactly that key, root and enterprise, so a first view under another
  key is dropped (`UnknownKey`), a server under another root fails TLS, and a
  view signed after later rotations is followed (`receive`). The organization
  then follows the TLS roots the latest verified view names. A token past its
  bounds is refused.
  Required scenarios: token-round-trip, token-pins-its-key,
  first-view-other-key-dropped, token-after-rotation-followed,
  invite-answer-carries-token, fingerprint-changes-with-key-or-root,
  tls-root-followed-from-view, out-of-bounds-token-refused.
  Evidence: `spec_entorg_023_*` in `tests/invite_token.rs`, plus `tests/wire.rs`
  and the Node vectors test.

**Eval/stress**: in ENT-1c-ix the fixture parses the token from the invite
answer, recomputes its fingerprint in Node, and checks the pinned key against
the first view. ENT-2d's `enterprise-join` story is the real consumer, and
ENT-2d (with the admin-screen work) draws the fingerprint on both screens.

---

### ENT-1c-v: the `ServedAuthority` client, the organization ports and the join port

**Changes**
- Move the ports (finding 1). `AuthorityFeed`, `AuthorityApply`, `FeedAnswer`
  and `ApplyAnswer`, plus the gateway's `BindAnswer` renamed `OrgBindAnswer`,
  move to `crates/nessa-enterprise/src/application/ports.rs`. The gateway `use`s
  them, with no re-export alias. `InProcessFeed` and `InProcessApply` stay in
  `nessa-gateway/src/enterprise/infrastructure.rs`.
- **The join port, fully defined here** (review finding 7), in the same file:

  ```rust
  #[async_trait]
  pub trait JoinTarget: Send + Sync {
      async fn join(&self, acceptance: Acceptance) -> JoinAnswer;
  }

  pub enum JoinAnswer {
      Joined { enterprise: EnterpriseId, revision: Revision },
      Refused(Refusal),
      Busy,
      Unreachable,
  }
  ```

  The caller hands over the acceptance only; the implementation signs the caller
  proof with the organization's own `StatementSigner`. Mapping: `committed` →
  `Joined`; a refusal code → `Refused`; `unauthenticated` and `forbidden` →
  `Refused(NotPermitted)`; `unknown_enterprise` (the invite's enterprise is not
  served here) → `Refused(AcceptanceStale)`; `busy` → `Busy`; `unavailable` and
  any transport failure → `Unreachable`. A join whose answer was lost and is
  sent again answers `Refused(OrganizationNotFree)`; the port reports that as
  it is, and the caller settles it by a view.
  ENT-2d implements only its own side: the gateway's join flow and accept screen
  in `crates/nessa-gateway/src/enterprise/` (ENT-2), the stored-link choice in
  `crates/nessa-server/src/composition/enterprise_link.rs`, and the rule for
  how an of-one reaches the served store (finding 6), which edits the `join`
  arm of `application/calls.rs` and `decide::join` in `domain/change.rs`. It
  should not need to edit `infrastructure/served/client.rs`; if it does, the
  path is lane-free under #2341.
- Shared workload TLS (finding 10): new
  `crates/nessa-deployment/src/infrastructure/workload_tls.rs` (`accepting`,
  `dialing`, `peer_is_named`, `leaf_spki_sha256`, from `WorkloadCredentials`).
  `leader_relay/infrastructure/tls.rs` is deleted and its callers use the lifted
  module; the leader-relay tests (`nessa-gateway/tests/leader_relay/`) are the
  evidence of no behaviour change. `leaf_spki_sha256` is the one function both
  serve (channel observed) and the client (channel claimed) call.
- New `crates/nessa-enterprise/src/infrastructure/served/client.rs`:
  `ServedAuthority`.
  - Built with `ServedAuthority::new(address: AuthorityAddress, pins:
    TlsRootPins, identity: Arc<dyn WorkloadIdentity>, signer: Arc<dyn
    StatementSigner>, organization)`.
  - One HTTP/2 or HTTP/1.1 client over rustls. The server name is the address
    origin's host; the server chain must end at a root whose SPKI hash is in the
    pins (first the token's, then the latest verified view's
    `authorityTlsRoots`). The client certificate comes from
    `WorkloadIdentity::credentials()`.
  - Each call: take the leaf of the connection it is sending on, compute
    `channel` with `leaf_spki_sha256`, draw a nonce, build the claim with
    `CallerProof::expected`, sign it as an `EnterpriseCall` statement, then
    `encode_request`, `POST /call` and `decode_response`. A renewed leaf opens a
    new connection, so the proof never names a leaf the connection did not
    present.
  - It implements `AuthorityFeed`, `AuthorityApply` and `JoinTarget`.
  - Answer mapping, written once in this adapter:
    - `committed` → `Committed`, `unchanged` → `Unchanged`, `bound` →
      `Bound(person)`.
    - `busy`, and `conflict` still present after the server's retries, → `Busy`.
    - `unavailable`, and any transport failure (connect, TLS, timeout, non-200,
      undecodable frame, `malformed` returned) → `Unreachable`.
    - A refusal code → `Refused(refusal)`.
    - `unknown_enterprise` → `Refused(Refusal::NotJoined)` for apply and
      `NotHeld` for view. Because `AuthorityCalls` answers `unknown_enterprise`
      only when `holder_of` finds none, and `unavailable` for a holder lost
      after lookup (ENT-1c-ii), this is the same answer `InProcessApply` gives
      for the same store answer (D8, finding 16).
    - `unauthenticated` and `forbidden` → `Refused(NotPermitted)` (D8).
  - The client does not retry. Retries are owned once, by the server's
    `apply_current` (gate 13).
- `crates/nessa-server/src/composition/enterprise_link.rs`: a new `served(...)`
  beside `of_one(...)`, building the same `EnterpriseLink` from `LinkPorts {
  feed, apply }` = `ServedAuthority` and a `ViewCache` pinned from
  `InviteToken::pins()`. Until ENT-2d stores the link, only tests and the eval
  world choose `served` [decision D9]. `GatewaySigner`
  (`composition/native_pairing.rs:370-378`) is the injected `StatementSigner`.
- **`EnterpriseFeed::watch(org)` is deferred, not planned in ENT-1c**
  (review finding 12). Contracts §5 lists it "in E1". The link already polls at
  a quarter of the view's maximum age (`nessa-gateway/src/enterprise/application.rs:606-610`),
  so watch only shortens how soon a change is seen, and no ENT-1 rule depends
  on it. A served watch needs a long-lived stream, and a caller proof made per
  request does not cover a stream for longer than its 60 s life; that needs its
  own proof design. This PR edits contracts §5 to say "`watch(org)`: after E1;
  E1 polls", and an issue for it is opened first (ADR numbering rule).

**State machine**: none new. The link's machine is `OrgLinkLeave` (ENT-2),
which already models late, lost and reordered answers; the client adds no state.

**Feature rule**
- **ENTORG-024**: The organization's link reaches a served authority only
  through one client, which answers as the in-process adapters do for the same
  authority answer: retries outlasted by contention are `Busy`, an unavailable
  store, a holder lost after lookup and any broken transport are `Unreachable`,
  a missing holder is `NotJoined` or `NotHeld`, and every refusal is `Refused`
  with its code. The link's own rules hold over it unchanged.
  Required scenarios: same-answers-as-in-process, transport-down-unreachable,
  busy-after-retries, holder-gone-after-lookup-unreachable,
  malformed-answer-unreachable, unauthenticated-refused, pinned-from-invite,
  wrong-tls-root-unreachable, join-port-mapping.
  Evidence: `spec_entorg_024_*` in `crates/nessa-enterprise/tests/served.rs`.
  A table runs each `AuthorityCalls` answer through a loopback serve (test server
  on the shared TLS module with rcgen certificates) into `ServedAuthority`, and
  compares it with `InProcessApply` and `InProcessFeed` over the same store
  answer. The existing `spec_entorg_017_*` and `spec_entorg_019_*` link tests are
  parameterised over `in-process` and `served`
  (`crates/nessa-gateway/src/enterprise/link_tests.rs`, lane-allowed after
  #2341).

**Eval/stress**: the link tests here, plus the authority stories once ENT-1c-ix
points the fixture at serve. A stress variant of `link_tests` drops or delays
the transport at random between request and answer, with 24 seeds, and requires
`LeaveKeepsEveryMember`'s observable form: every member the registry had is in
the finished of-one.

---

**Rev 3 (from ENT-1c-ii's authority review):** `InProcessApply` and
`InProcessFeed` in `crates/nessa-gateway/src/enterprise/infrastructure.rs`
become thin adapters over `AuthorityCalls::answer(&Caller::Organization(..))`,
mapping `Answer` to `ApplyAnswer` / `FeedAnswer` through the same one mapping
function `ServedAuthority` uses, and their own holder lookup, store-answer
mapping and signing are deleted. ENTORG-024's same-answers check then holds by
construction instead of comparing two owners.

---

### ENT-1c-vi: `nessa enterprise serve` and `nessa enterprise found`

**Changes**
- CLI: `crates/nessa-gateway/src/cli/entrypoint/arguments.rs` gets
  `Command::Enterprise(EnterpriseCommand::{Serve, Found, RotateKey})` and
  `ENTERPRISE_HELP` in `entrypoint/mod.rs`. Dispatch in
  `crates/nessa-server/src/composition/root.rs` next to `EgressServe`.
- `crates/nessa-server/src/composition/enterprise_command.rs` (ENT-1 creates it):
  - `serve`:
    - `Environment::from_system()`, then `leader::lead_with(Wait::UntilFree)`
      (lease and epoch); further replicas stand by.
    - SQL store: `SqlEnterpriseStore` on `SqlStore::sqlite(path, SCHEMA, epoch)`
      locally, or Postgres through `NESSA_DEPLOYMENT_DATABASE_URL`.
    - `AuthoritySigner::ensure(secret_store, epoch)` on the deployment secrets.
    - `CedarEnterprisePolicy::new()`, then `AuthorityCalls` with
      `AuthorityAddress { origin: NESSA_ENTERPRISE_PUBLIC_ORIGIN, tls_root_sha256 }`,
      the root hash computed from serve's own serving chain.
    - `CallerCheck` with that origin as audience, and an `OidcVerifier` per
      identity source (D2).
    - Listener: `NESSA_ENTERPRISE_LISTEN`, over
      `nessa_deployment::infrastructure::workload_tls::accepting`. Client roots
      from `NESSA_ENTERPRISE_CLIENT_ROOTS` (a PEM bundle of member deployments'
      workload roots) (D1). Optional `NESSA_ENTERPRISE_NEXT_TLS_ROOT` (PEM) puts
      the next root into the views' `authorityTlsRoots` during a rotation (D3).
    - Lease loss stops serving, as the egress `keep_hold` does: the listener
      closes, and a call already decoded answers `unavailable`.
    - On a term start: the finish-leave scheduler starts (ENT-1c-vii), the
      rotation audit reconciles (ENT-1c-viii), and the nonce seen set is new.
    - Serve does **not** read or refuse `NESSA_IDENTITY_*`. Contracts §1's ban
      is on a gateway of a served enterprise, not on the authority (review
      finding 11); the scenario moves to ENT-2d (section 7).
  - `found`: an operator one-shot under the lease. It founds the served
    enterprise from flags (`--id`, `--name`, `--issuer`, `--client`,
    `--membership`, `--founder-subject`) through `EnterpriseStore::found` with
    `Actor::Authority`, and prints the `Founded` answer as JSON on stdout. A
    product process must not refound on every start [decision D7].
- `crates/nessa-enterprise/src/infrastructure/served/server.rs`: axum, out of the
  `eval` feature into a normal dependency. `POST /call` → decode → `CallerCheck`
  (with the connection's leaf SPKI hash) → `AuthorityCalls` → `encode_response`.
- HTTP answers, serve's equivalents of the stand-in's statuses (finding 17;
  contracts §6; review finding 12):

  | Stand-in | Case | Serve |
  |---|---|---|
  | 400 | the body is not a request frame (no id to answer to) | 400, plain-text reason, no frame. The client maps any non-200 to `Unreachable` |
  | 401 | no actor header | no client certificate, or one not under the client roots: the TLS handshake fails and there is no HTTP answer. A certificate accepted but a proof missing, bad, replayed or for another channel, authority, request or change: 200 with error `unauthenticated` |
  | 403 | another organization's view | 200 with error `forbidden` (Cedar) |
  | 500 | the response does not encode | 500, plain-text reason |
  | — | the store fails, or the lease is lost mid-call | 200 with error `unavailable` |

  Every decoded request gets a frame with its id, so the client has one place
  that tells a decision from a transport fault.
- `crates/nessa-enterprise/Cargo.toml`: axum, tokio net, rustls and tokio-rustls
  become normal dependencies, and `eval` shrinks to what the stand-in still
  needs until ix.

**State machine**: the authority process lease and fence is
`AuthorityStoreWrite` (`DeposedNeverCommits`) and `AuthorityKeyRotation`
(`DeposedNeverRotates`). Serve composes them and adds no ordering. Check that
the existing pages' `sources:` name the new composition file and advance their
checkpoint.

**Feature rule**
- **ENTORG-025**: `nessa enterprise serve` keeps every record, audit entry and
  key across a restart. Only the replica that holds the deployment lease answers
  writes or signs views; a replica that lost it answers `unavailable` and writes
  nothing. A frame it cannot decode gets no frame back; a caller it cannot prove
  is `unauthenticated`; a proven caller Cedar refuses is `forbidden`.
  `nessa enterprise found` founds an enterprise once and refuses an id already
  used.
  Required scenarios: restart-keeps-records, deposed-replica-writes-nothing,
  standby-takes-over, found-once, views-signed-by-the-keyring,
  http-answers-per-case.
  Evidence: `spec_entorg_025_*` in `crates/nessa-server/tests/enterprise_serve.rs`
  [unverified: nessa-server test layout] on SQLite, and on Postgres where the job
  provides it.

**Eval/stress**: the ENT-1c-ix cutover. Restart is played by
`world.faults.restart(AUTHORITY_PROCESS)` (ENTCHAOS-002 already lists "an
authority restart").

---

### ENT-1c-vii: serve finishes leaves when they are due

**Changes**
- `crates/nessa-enterprise/src/application/leave_finish.rs`:
  `LeaveFinisher { authority, store, ids, clock }`. **It holds no max age**
  (review finding 5).
  - On each term start it rebuilds a due queue from a new
    `EnterpriseStore::leaving() -> StoreRead<Vec<(EnterpriseId, OrganizationId,
    Milliseconds)>>`, which returns each Leaving row's stamped
    `leave_due_at_ms` as the record holds it. Memory and SQL implement it
    [unverified: whether SQL needs an index column].
  - It re-arms after each Leave or RemoveOrg commit it answered, by reading
    that row's stamp back.
  - It sleeps with `nessa_timer::clock::sleep` (warps in eval) until the stamp,
    **checks `now >= leave_due_at_ms` itself before calling `decide`**, then
    applies `Change::FinishLeave { organization, next_of_one: ids.enterprise_id() }`
    with `Actor::Authority` through `apply_current`.
  - `not_leaving` (finished by another replica or term) drops the item.
    `unavailable` or `busy` retries with backoff. `leave_not_due` re-reads the
    stamp and sleeps again.
- **Audit choice** (review finding 12): the finisher checks due-ness before
  `decide`, and `decide`'s `leave_not_due` refusal stays audited like every
  other refusal (finding 15). The finisher reads its clock, compares it with
  the stamp, and passes a later reading to `decide`, and the stamp never moves
  (ENT-1c-i), so a finisher-made `leave_not_due` needs a clock that ran
  backwards between the two reads; if one happens, it is one audited refusal
  per arm, not one per tick. The other choice, not auditing that refusal,
  would leave one refusal kind unrecorded, which "Audit evidence is part of the
  behavior" does not allow for a decision the domain made. The comparison does
  not make the finisher a second owner of the due time: it reads the stamp the
  record owns.
- `enterprise_command.rs`: the finisher runs only inside the leader's term
  (`Scheduler::spawn` on the term) and stops with it.
- Audit: the commit already appends `Committed { created }` and `SplitFrom` with
  `actor: Authority` and the cause naming the request (contracts §5). No human
  is invented.

**State machine**: `AuthorityLeaveFinish` (ENT-1c-i). This PR adds the
scheduler source to its page's `sources:` and stamps its `sourceRevision`.

**Feature rule**: ENTORG-020 gains the scenarios finisher-finishes-at-due,
finisher-survives-restart, finisher-after-leader-change,
deposed-finisher-commits-nothing, finished-elsewhere-dropped,
finisher-never-audits-not-due.
Evidence: `spec_entorg_020_*` in `crates/nessa-enterprise/tests/leave_finish.rs`,
with the sim clock and two replicas on one SQLite file with fence raises. The
last scenario counts audit entries across many re-arms.

**Eval/stress**: a new story,
`verification/eval/enterprise/stories/authority-leave-finishes.ts` (ENTORG-020,
finisher-finishes-at-due). It lands in ENT-1c-ix, because it needs serve in the
world:
1. a fixture org leaves;
2. the world clock warps to just under the due time, and the records surface
   still shows Leaving, with no `leave_not_due` entry;
3. the authority restarts;
4. the clock warps past the due time;
5. the records surface shows the `SplitFrom` and one `created` entry.

---

### ENT-1c-viii: `nessa enterprise rotate-key` records each rotation

**Changes**
- `crates/nessa-enterprise/src/domain/audit.rs`: an authority-level entry,
  `AuthorityAuditEntry { at_ms, initiator: Initiator, event }`, where `event` is:
  - `RotationAsked { from }`
  - `KeyRotated { asked, epoch, from, to, before, after }`
  - `RotationNotMade { asked, reason: Moved | Deposed | Unavailable }`
  - `RotationFound { epoch?, from, to }` (a rotation in the keyring with no
    matching ask).
  Not per enterprise: one keyring signs for every enterprise served.
  `AuthorityAuditEntry::restored` refuses impossible histories (audit evidence
  rule 6): a `KeyRotated` naming an ask that is missing, settled twice, or has
  another `from`.
- SQL schema: table `authority_audit(entry, body)` in both dialects, plus the
  codec. Memory: same. Port `AuthorityAudit { append, read }` in
  `application/ports.rs`. **Appends are fenced**: they go through the same
  `SqlStore` epoch fence as enterprise writes, so a replica or one-shot whose
  epoch was raised past appends nothing, and the append answers `Deposed`
  (contracts §5).
- `enterprise_command.rs` `rotate-key` [decision D5]: **every serve replica
  must be stopped**, the leader and every standby. The command takes the lease
  with `leader::lead_now` (`Wait::No`); while any replica holds the lease it
  fails with the existing "another replica leads this deployment" and writes
  nothing. A standby left running would take the lease as soon as the leader
  stopped (finding 11), so the runbook says "stop all replicas", and the
  error says so too. Steps:
  1. `Initiator::operator(account_name::login())`. With no login it refuses and
     writes nothing.
  2. Reconcile (below).
  3. Append `RotationAsked { from: signer.key() }`. If the append fails or is
     deposed, stop: nothing is rotated.
  4. `AuthoritySigner::rotate(epoch, from)`. `Some(KeyRotated)` appends
     `KeyRotated` with the keyring revisions. `None` (moved) appends
     `RotationNotMade::Moved`. `Deposed` (the lease was taken after step 3)
     appends nothing, because the append is fenced too; the next Reconcile
     settles the open ask.
  5. Print the evidence as JSON on stdout.
- Reconcile, in `application/rotation_audit.rs`, runs at `rotate-key` start and
  at serve term start. It compares the keyring's kept rotations
  (`MAX_KEPT_ROTATIONS = 8`) with the audit. A kept rotation with no
  `KeyRotated` is settled against the newest open `RotationAsked` with the same
  `from`, keeping that ask's initiator. With no matching ask it is recorded as
  `RotationFound`, with no initiator invented. An open ask with no rotation
  under its `from` is settled `RotationNotMade::Deposed`.

**State machine**: extend the existing owner `AuthorityKeyRotation` (gate 15).
New events: Ask (fenced audit append), **Depose (between Ask and Rotate: another
replica or one-shot raises the epoch)**, Crash (between any two steps), Record
(fenced), and Reconcile. New variables: `asks` and `audited`.
- Invariants:
  - `EveryRotationAudited`: once no rotate-key run is in flight and Reconcile
    has run, every rotation in `made` is audited.
  - `InitiatorNeverInvented`: an audited rotation's initiator is its ask's, or
    none.
  - `AuditNamesOnlyMade`: audited ⊆ made.
  - `DeposedNeverAudits`: no audit entry is appended under an epoch below the
    store's fence.
- Controls:
  - `AskFirst == FALSE` (rotate, then append) → `InitiatorNeverInvented` or
    `EveryRotationAudited`, via a crash between the two.
  - `Reconcile == FALSE` → `EveryRotationAudited`.
  - `MatchFrom == FALSE` (settle against any open ask) → `InitiatorNeverInvented`.
  - `RecordWhenMoved == FALSE` → `AuditNamesOnlyMade` (records `KeyRotated` for
    a `Moved` answer).
  - `AuditFenced == FALSE` → `DeposedNeverAudits`, via Ask, Depose, then the
    deposed run recording `KeyRotated` for a rotation the new leaseholder made.
- The existing controls must still break their rules. If TLC's state count
  grows past the page's bounds, split the audit into a shared-model page linked
  from `authority-key-rotation.md` and say so [unverified].

**Feature rule**
- **ENTORG-026** [model]: `nessa enterprise rotate-key` runs only with every
  serve replica stopped, and records who asked before it rotates. Every rotation
  the keyring makes is recorded in the authority's audit with its keys and
  keyring revisions, attributed to the operator who asked or, if no ask matches,
  to no one. A keyring that moved records that no rotation was made. A run that
  lost the lease appends nothing, and the next reconcile settles its ask. With
  no login, or with an audit that cannot be written, it rotates nothing.
  Model rules: enterprise-authority-key-rotation#EveryRotationAudited,
  #InitiatorNeverInvented, #AuditNamesOnlyMade, #DeposedNeverAudits
  Required scenarios: rotation-recorded-with-initiator, no-login-refused,
  replica-running-refused, audit-down-rotates-nothing,
  moved-keyring-recorded-not-made, deposed-after-ask-appends-nothing,
  crash-after-rotate-reconciled, restored-history-checked.
  Evidence: `spec_entorg_026_*` in `crates/nessa-enterprise/tests/signer.rs`
  (memory secret store, crash points injected by a failing audit fake, a fence
  raise between ask and rotate), plus `enterprise_command.rs` tests for the
  login and replica-running paths, like `spec_dadm_*`.
- Feature file plan line "`authority` `nessa enterprise rotate-key` records each
  rotation…" → `[x]`.

**Eval/stress**: `harness.rotateSigner()` stops being `NotReachedError`. In
ENT-1c-ix it stops serve (the eval world runs one replica), runs `nessa
enterprise rotate-key`, restarts serve, and reads the next view. The view
carries one more rotation, and Node checks the chain against the vectors. The
records surface shows the `KeyRotated` with `operator:<login>`. The step goes in
`authority-fault-hooks.ts` (ENTCHAOS-002), so the rule keeps three or fewer
stories.

---

### ENT-1c-ix: the eval world runs serve, and the stand-in is deleted

**Changes**
- Delete `crates/nessa-enterprise/src/bin/eval_authority.rs`, the
  `[[bin]] nessa-enterprise-eval` and the `eval` feature in
  `crates/nessa-enterprise/Cargo.toml`.
- `crates/nessa-eval-control/src/lib.rs`: `Flag::EnterpriseStoreUnavailable`
  (`"enterprise-store-unavailable"`) in `Flag::ALL`. `SqlEnterpriseStore::apply`
  and `found` answer `Unavailable` while it is set, in one place in
  `infrastructure/sql/mod.rs`; a no-op outside an eval build. Its test sits beside
  `crates/nessa-sql/tests/eval.rs`.
- Eval records surface: `infrastructure/served/eval_records.rs`, compiled only
  under nessa-server's `eval` feature (`nessa-eval-control/active`). `GET
  /eval/records` and `GET /eval/health` on a loopback listener given by
  `NESSA_ENTERPRISE_EVAL_LISTEN`, keeping the stand-in's shapes, including the
  two-pass settle and `boot` (D6). The records include `authority_audit`. The
  `x-nessa-eval-boot` header on `/call` is compiled only in that build.
- `verification/eval/src/gateway-env.ts`: `AUTHORITY_BUILD` and
  `authorityExecutable` point at the eval `nessa` binary (`enterprise serve`).
  `capabilities.ts` `enterprise-authority` and `enterprise.authority` lose
  "(the in-memory stand-in…)".
- `verification/eval/src/enterprise.ts`:
  - Prepare a workload CA and a client certificate per fixture org, and a server
    certificate, with the `openssl` helper `pair.ts` uses (`pair.ts:261-290`).
  - An Ed25519 key per fixture org (private keys stay in the fixture).
  - Each call: the channel hash from the fixture org's own client leaf (Node
    `X509Certificate` public key exported as SPKI DER, SHA-256), a nonce, the
    claim from the vectors' canonical bytes, and an `EnterpriseCall` statement.
    Joins use the same path.
  - Run `nessa enterprise found`, then `serve`, with
    `NESSA_ENTERPRISE_PUBLIC_ORIGIN` set to the loopback origin.
  - `send()` dials over mTLS and pins the server root from the invite token.
  - `storeUnavailable` writes the flag through `world.faults`.
  - `issueStaleViews` warps the world clock past `maxAgeMs` (finding 12).
  - Admin calls carry an ID token from the eval OIDC issuer
    (`src/hosted-oidc.ts`) requested with `nonce = base64url(intent)`
    [unverified: whether `hosted-oidc.ts` passes a nonce through; add it if not].
  - The fixture orgs' enterprises of one: D7.
- Stories:
  - `authority-fault-hooks.ts`: its stale-view step becomes "after a world warp
    past half the maximum age, a view request with `after` = the held mark
    answers a fresh `view`, not `notModified`, and its `issuedAtMs` follows the
    warped clock"; its rotate step is real (ENT-1c-viii); and a new step replays
    a captured `org-a` call over `org-b`'s connection and requires
    `unauthenticated` with no change in the records (ENTORG-022
    proof-on-another-channel-refused). The ENTCHAOS-002 wording "views issued
    already past their maximum age" becomes "views held past their maximum age
    by the world's clock", in `enterprise-chaos-and-load.md` in this PR.
  - The `enterprise-chaos-under-faults.ts` actions (`authorityActions`) run
    unchanged, plus `enterprise-authority-restart` if not already listed
    [unverified].
  - New `authority-leave-finishes.ts` (ENTORG-020, from ENT-1c-vii).
  - `authority-down.ts` and `enterprise-join.ts` now reach serve. Their
    placeholders stay, because both need an organization gateway linked to the
    served authority, which needs ENT-2d's join (finding 6). Each placeholder's
    text names ENT-2d.
- Contracts §10: delete "Eval stand-in until E1" and replace it with one
  paragraph on serve's eval surface (flag, records surface, world clock, seeded
  of-ones). Feature file: the plan line for `serve` → `[x]`.
- `phases.json`: no change; `done` stays false (finding 19).

**Eval/stress coverage at the end of ENT-1c**: ENTCHAOS-002
(`authority-fault-hooks`, chaos run with a restart), ENTORG-020
(`authority-leave-finishes`), ENTORG-026 (rotation step), ENTORG-022 (replay
step). Oracle controls the eval rule requires ("Prove it bites"):
- a planted audit row with no answer → `answersMatchAudit`;
- a planted second commit at one revision → `oneWinnerPerRevision`;
- a finish planted before due in the records surface → the leave story's check;
- a `leave_not_due` refusal planted per re-arm → the leave story's
  no-refusal check;
- a `KeyRotated` with no initiator → the rotation check;
- for the replay step: a control fixture that sends `org-a`'s proof on
  `org-a`'s own connection and must be accepted, so the step's
  `unauthenticated` is shown to come from the channel and not from a broken
  fixture [unverified: whether that is enough "bite" for the eval rule, or the
  step needs a build with the channel check switched off].

---

## 5. Summaries

### Feature-file rules added

| Rule | Kind | PR | Owner file |
|---|---|---|---|
| ENTORG-020 | model + scenarios | i, vii | `design/features/enterprise/enterprise-membership.md` |
| ENTORG-021 | property + scenarios | ii | same |
| ENTORG-027 | model + vectors | ii-b | same |
| ENTORG-022 | scenarios | iii | same |
| ENTORG-023 | scenarios | iv | same |
| ENTORG-024 | scenarios | v | same |
| ENTORG-025 | scenarios | vi | same |
| ENTORG-026 | model + scenarios | viii | same |
| ENTCHAOS-002 | wording only | ix | `enterprise-chaos-and-load.md` |

ENTORG-027 takes the number after 026 so the rev 1 numbers other threads may
already cite do not move. If PRs land in a different order, renumber at merge:
the number goes to the PR that merges first (rule IDs are kept once merged).

### Models and controls

| Model | New or changed | Invariants | Controls (flag → rule) |
|---|---|---|---|
| `CallerProof` | new (ii-b) | ChannelBound, AudienceBound, OrganizationBound, AdminIntentBound, JoinKeyHeldByStore, OnceWithinTerm | CheckChannel→ChannelBound; CheckAudience→AudienceBound; KeyFromClaimedOrg→OrganizationBound; CheckIntent→AdminIntentBound; JoinKeysFromAcceptance→JoinKeyHeldByStore; NonceCache→OnceWithinTerm |
| `AuthorityLeaveFinish` | new (i) | NoFreshJoinedAtFinish, FinishedOnce, DeposedNeverFinishes, RepeatLeaveChangesNothing; liveness FinishesWhileLed stated separately | GuardInDecide, MarginIs4S, StampAtRead, DueStamped→NoFreshJoinedAtFinish; FenceChecked→DeposedNeverFinishes; RepeatUnchanged→RepeatLeaveChangesNothing; CheckLeaving→FinishedOnce |
| `AuthorityKeyRotation` | extended (viii) | + EveryRotationAudited, InitiatorNeverInvented, AuditNamesOnlyMade, DeposedNeverAudits; new Depose step between Ask and Rotate | AskFirst, Reconcile, MatchFrom, RecordWhenMoved, AuditFenced |
| `OrgLinkLeave` | prose: cites NoFreshJoinedAtFinish as its assumption | — | — (receipt not rerun) |
| `AuthorityStoreWrite`, `AuthorityUnderFaults` | sources and checkpoint only (vi, ix) | — | — |

Every model change follows nessa-docs `references/model-review.md`: an
independent adversarial review against source, an unmodified baseline, each
control breaking its named rule with an inspected trace, and receipts saved
with `pnpm docs:state:models --write` for the touched pages only.

---

## 6. Open design questions (recommendation, then the alternative)

**D1. How the authority authenticates an organization.**
Recommended: mTLS proves a member workload, and the caller proof (section 3)
proves which organization acts, over that very connection.
- The peer chain must end at a root in `NESSA_ENTERPRISE_CLIENT_ROOTS` (member
  deployments' workload roots, which E7 sets on AWS), and the leaf must name a
  gateway workload.
- The caller proof names that leaf's SPKI hash, this authority's origin, the
  request and a nonce, and is signed by a key in the acting organization's
  `OrgRow.keys` as the store holds it. A join is signed by a key of the joining
  organization's current of-one as the store holds it.

Every call needs both, `view` and `join` included. `view` needs the proof
because one deployment can host many organizations (cells, `cell-tenancy`) and
a view carries people records. With the channel in the claim, another member
workload that captures a proof cannot use it, even within its 60 s life (rev 1
allowed exactly that). No org mapping goes into certificates.
Alternative: certificates whose identity is the organization, with no proofs.
Simpler per call, but it ties certificate issuance to org keys and their
rotation, and the per-deployment workload CA cannot issue them today.
[Unverified: whether gateway workload leaves name the deployment in a form
`DeploymentId` parses, as `of_sandbox_name` does for sandboxes.]

**D2. How an enterprise admin's `session` is authenticated.**
Recommended: `session` is a **fresh ID token per admin change**, from the
enterprise's own sign-in source, requested with
`nonce = base64url(admin_intent(change, expectedRevision))`. Serve verifies it
with `OidcVerifier` against the record's `IdentitySource` (issuer, client):
signature by JWKS, `exp`, `iat` within 10 min, and the nonce equal to the intent
it computes from the frame. It resolves the person by `Binding { issuer, client,
sub }` in the holding record; Cedar `enterprise.manage` decides from the
record's admins and standing. The relaying org's caller proof carries the same
intent. A relaying member gateway, or anyone who captured the token, can replay
it only for the same change at the same revision, which the revision check makes
a no-op after the first commit; it cannot reuse it for any other change.

The flow this needs, which ENT-1c does not build (ENT-2d builds the relay; the
admin-screen work builds the screen) [unverified owner of the screen]:
1. The admin composes a change on the desktop admin screen; the gateway reads
   the current revision and computes the intent with `admin_intent`.
2. The desktop (or the gateway's hosted sign-in) starts an OIDC authorization
   code + PKCE request to the enterprise's issuer with `nonce = intent`, first
   with `prompt=none` so an existing IdP session answers without a screen.
3. With an ID token back, the gateway relays `enterprise.admin { session,
   expectedRevision, change }` under its caller proof.
4. A `conflict` (the revision moved) needs a new intent and so a new token:
   the screen re-reads, the admin confirms again, and steps 2-3 repeat.

Cost: one IdP round trip per admin change (a redirect with `prompt=none` when
the IdP session is live; an interactive sign-in when it is not, or when the IdP
refuses silent sign-in); no batching of several changes under one token in E1;
each conflict costs another round trip; and IdP rate limits apply to admin
bursts. Admin changes are rare, so this is acceptable; the alternative below is
cheaper but lets one organization take over the enterprise.
Alternative: the relaying org signs an `AdminSession { person }` statement.
That works for a local issuer the authority cannot verify, but any member
gateway could act as any enterprise admin who is its member. If the local-issuer
case matters (a served enterprise whose issuer is a gateway's own `nessa-local:`
issuer), refuse admin changes there (`unauthenticated`) rather than trusting the
org.

**D3. Invite token encoding and integrity.**
Recommended: **unsigned**.
`NESSA-INVITE-1.<base64url(canonical JSON body)>`, body
`{ v: 1, enterprise, enterpriseName, invite, organizationName, expiresAtMs,
issuedAtMs, authority: { origin: HttpOrigin, tlsRootSha256 }, viewKey }`, with
the view's canonical encoder and strict decoder and generator-owned bounds
(origin 2048 bytes; whole token at most 4 KiB). Rev 1 signed it with the view
key it carries; anyone who swaps the key can re-sign, so that signature added no
integrity.

Its integrity comes from the channel the two admins hand it over, trust on
first use. To make a swap visible, both screens show
`InviteToken::fingerprint()`: the first 10 bytes of
SHA-256(`nessa-invite-fingerprint/v1` ‖ enterprise ‖ viewKey ‖ tlsRootSha256),
in Crockford base32 as four groups of four characters. The enterprise admin sees
it next to the invite answer; the org admin sees it on the join screen before
accepting, and they compare it out of band (a call, a different chat). The
invite id is random and acts as a bearer secret until used or expired, so
contracts §10 says to treat the token as a secret.

Alternatives:
- **Mandatory fingerprint confirmation**: the join screen does not accept
  until the org admin types or ticks the fingerprint the enterprise admin read
  out. Stronger against a careless glance, at the cost of a required second
  channel every time.
- **Trust the authority's web-PKI TLS identity**: the token names only the
  origin; the client checks the server against public roots, and pins the view
  key of the first view fetched over that connection. No fingerprint to
  compare, but trust moves to every public CA and to DNS for that origin, and a
  self-hosted authority needs a public certificate.
- Carrying the TLS root PEM instead of its hash: larger, but no custom verifier.

**TLS root pin rotation.** Views gain `authorityTlsRoots` (1 or 2 SPKI hashes),
signed with the view and therefore trusted through the pinned view key and its
rotation chain. The org's client accepts a server chain ending at any root the
latest verified view names (the token's root until the first view). To rotate:
1. the operator sets `NESSA_ENTERPRISE_NEXT_TLS_ROOT`; views now name both
   roots;
2. wait at least the maximum age, so every organization that is reachable has
   a view naming both;
3. switch serve's serving chain to the new root;
4. remove the old root from the setting.
An organization that fetched no view during step 2 fails TLS (`Unreachable`)
and needs a fresh token from its enterprise admin, handed over and checked as
at first join (ENT-2d's re-link flow) [decision]. The pin requires a rustls
`ServerCertVerifier` that accepts a chain whose root SPKI matches a pin
[unverified: helper availability].

**D4. Where the finish-leave timer state lives.**
Recommended: in the enterprise record, as a due time. `OrgRow.leave_due_at_ms`
is stamped by `decide` at the Leave or RemoveOrg commit from `facts.now_ms`, the
max age in force and `LEAVE_MARGIN_MS`. `decide` refuses `leave_not_due` before
it, so the guard holds whatever the timer does, and `leaving()` returns it, so
the finisher keeps no max age. Max age now has one reader for this rule (the
commit), where rev 1 had three (`decide`, the finisher and the store setting
each holding it).
The scheduler's queue is a cache, rebuilt from `leaving()` at each term start,
running only inside the leader's term. Its `FinishLeave` commits under the store
fence (`AuthorityStoreWrite#DeposedNeverCommits`). Two leaders racing meet the
revision check and `not_leaving`.
Alternatives:
- store `leaving_since` and compute due from the current max age at finish
  (rev 1): a lowered setting or two replicas with different settings move the
  due time (the model's `DueStamped` control);
- derive the time from the Leave commit's `AuditEntry.at_ms`: no record change,
  but `decide` could not hold the guard;
- an in-memory timer restarting from now on boot: safe, but a crash loop or
  leader churn postpones the finish without bound.

**D5. How rotate-key gets its initiator and the lease.**
Recommended: as the deployment commands do: `Initiator::operator(account_name::login())`,
refusing with no login, as a one-shot under `leader::lead_now` (`Wait::No`)
**with every serve replica stopped**, standbys included. That makes it the
leaseholder for its epoch, which `AuthoritySigner::rotate(epoch, from)` needs.
Orgs keep serving their members on held views meanwhile (rule 5). On restart,
serve re-signs under the new key with the rotation chained.
Alternatives:
- rotate-key takes the lease with `Wait::UntilFree`, so only the leader has to
  stop: it then competes with the standbys, and if one wins it waits for that
  standby to stop; less downtime, but the run's start is not predictable;
- rotate online through an owner-only Unix socket on serve, with the initiator
  from peer credentials (as `nessa-gateway/src/terminal/helper_socket.rs` reads
  them) mapped to a login. No downtime, but a new operator surface and a
  peer-cred-to-login path that does not exist yet. Revisit if E7 needs
  zero-downtime rotation.

**D6. Eval records surface.**
Recommended: compile-gated eval HTTP routes on a loopback listener inside serve,
reading the same store handle. A second process opening the database would
raise the epoch (`SqlStore::sqlite(path, schema, epoch)`) and fence serve.
Alternative: a `nessa enterprise audit --json` product command, which while
serve runs needs a read-only open path `nessa-sql` does not have [unverified].

**D7. How enterprises are founded, and the fixture's org enterprises of one.**
Recommended: `nessa enterprise found` for the served enterprise (product). For
the fixture's `org-a` and `org-b` enterprises of one, `found --of-one
<org>=<key>` exists only in the eval build (compile-gated) until ENT-2d decides
how a joining organization's of-one reaches the served store (finding 6). It
seeds exactly the org row and key a join proof is checked against (section 3).
ENT-2d then deletes the flag.
Alternative: teach `decide` now to adopt an unknown holder from the acceptance.
That is ENT-2d's design, and with rev 2's proof it would also have to say where
the trusted key comes from.

**D8. Answer codes outside the agreed mapping.**
Recommended:
- `unknown_enterprise`: `Refused(NotJoined)` for apply and `NotHeld` for view,
  the same as `InProcessApply::holder`. This holds because `AuthorityCalls`
  answers `unknown_enterprise` only when `holder_of` finds nothing, and
  `unavailable` when the holder vanishes after lookup, which is where
  `InProcessApply` answers `Unreachable` (finding 16).
- `unauthenticated` and `forbidden`: `Refused(NotPermitted)`, logged with the
  code. The link must not loop on a key the authority does not know.
- `malformed`: `Unreachable` with an error log (a protocol fault, not a
  decision).
Alternative: widen `ApplyAnswer` with `Unauthenticated`. More precise, but it
changes ENT-2's link match arms (gate 16: only if the link would act
differently).

**D9. "Embedded composition" from the feature plan.**
The plan line "`nessa enterprise serve`, embedded composition (E1c)" and the
contracts crate layout suggest the enterprise of one moves to a durable store in
E1. Recommended: confirm with the coordinator. If it stays in E1, add ENT-1c-x
after ENT-1c-vi: the embedded authority on the gateway's SQL store,
`AuthoritySigner::ensure` on the gateway's secrets and pinned keys in the
registry, giving stable person ids across restarts, which ENT-2d's join needs.
Otherwise move the line to ENT-2d.

**D10. The organization journal's rotation record.** Gateway-side (`ViewCache`,
journal). Recommended: hand it to ENT-2d, where the gateway first follows a
served authority's rotations. Alternative: fold it into ENT-1c-v.

---

## 7. Ownership with other threads

- **ENT-2 (gateway link):** ENT-1c-v moves its ports into `nessa-enterprise` and
  renames `BindAnswer` → `OrgBindAnswer`. Agree on the rename before v opens.
  `link_tests.rs` becomes parameterised over two transports.
- **ENT-2d:** consumes ENT-1c-ii-b (`CallerProof`, `admin_intent`,
  `AuthorityAddress`), ENT-1c-iv (token, `pins`, `fingerprint`, TLS root pins)
  and ENT-1c-v (`ServedAuthority`, `JoinTarget`). It owns finding 6, which the
  real join now depends on (section 3), D7's later half, D10, possibly D9, the
  re-link flow for a missed TLS root rotation, and drawing the fingerprint on
  the join screen. **It also takes the `identity-env-refused` scenario**, moved
  out of ENTORG-025: contracts §1 bans `NESSA_IDENTITY_*` on a gateway of a
  served enterprise, so the check and its scenario belong to that gateway's
  start. The files it is expected to edit are listed under ENT-1c-v.
- **Admin screens and sign-in (ENT-2d's relay, plus the admin-screen work)
  [unverified owner]:** the per-change ID token flow in D2 and the enterprise
  admin's fingerprint display in D3.
- **ENT-4:** adds `StatementKind::VisitorSession` to the same nessa-auth enum as
  ENT-1c-ii-b's `EnterpriseCall`. Whichever lands second rebases.
- **ENT-8:** `verification/eval/src/enterprise.ts` is ENT-8's file. ENT-1c-ix
  rewrites it after #2341 merges.
- **P2-0:** #2341 (lane). The `nessa-deployment/Cargo.toml` edit in ENT-1c-v is
  P2-0-owned but consumed by ENT-1, so it is lane-legal.
- **P2-2:** `composition/root.rs` dispatch is consumed by ENT-1. `store-contract.yml`
  is not touched.

## 8. Not verified

- Exact plumbing of `max_age_ms` into `ChangeFacts`.
- Whether `CLOCK_SKEW_MS` bounds two clocks' disagreement (margin 2×) or one
  clock's offset (margin 4×).
- Whether the SQL store needs an index for `leaving()`.
- Where the enterprise Cedar row table lives.
- The nessa-server test layout for serve.
- Whether gateway workload certificates name their deployment in a parseable SAN.
- A rustls root-SPKI pin verifier.
- A read-only `nessa-sql` open.
- Whether the chaos actions already include an authority restart.
- TLC state counts for the extended `AuthorityKeyRotation` and for `CallerProof`
  with the hostile workload.
- The lane owner of `crates/nessa-auth/src/adapters/oidc*`, and whether
  `hosted-oidc.ts` passes an ID token nonce through.
- Who owns the admin screens that request a per-change ID token and show the
  fingerprint.
- Whether the replay step's eval control bites enough (ENT-1c-ix).

None of the models or tests above were run. This is a plan.

---

## 9. Rev 2 changes

| # | Review finding | Where it is handled now |
|---|---|---|
| — | Structural: one caller proof | New section 3 "Caller proof"; new PR ENT-1c-ii-b (owner type `domain/caller_proof.rs`, model `CallerProof` with negative controls for another-channel replay, another-org statement, admin token relayed for another change, forged join proof, plus audience and nonce); rule ENTORG-027; D1, D2 and ENT-1c-iii rewritten to use it |
| 1 | BLOCKER: self-certified join proof; acceptance bytes without request id | Section 3 check step 3 (key from the held of-one's `OrgRow.keys`, never `acceptance.keys`); finding 7; dependency on ENT-2d's of-one rule stated in section 3, finding 6, D7 and section 7; `acceptance_bytes` and its domain removed, and the join's acceptance is covered by the caller proof's request hash (section 3 "The carrier"); control `JoinKeysFromAcceptance` |
| 2 | Statement not tied to the channel or authority | `CallerProof.channel` (client leaf SPKI hash) and `audience` (section 3); `leaf_spki_sha256` shared by serve and client (ENT-1c-v); D1; controls `CheckChannel`, `CheckAudience`; ENTORG-022 scenarios; ENT-1c-ix replay step |
| 3 | Admin ID token is a bearer credential for any change | `intent` in the caller proof and OIDC `nonce = base64url(intent)` checked by serve (section 3 step 6, ENT-1c-iii); `admin_intent` single owner (ii-b); D2 describes the per-change token flow and its cost; control `CheckIntent` |
| 4 | Invite token signed by the key it carries | D3: unsigned token, TOFU over the admins' channel, `InviteToken::fingerprint()` on both screens; alternatives (mandatory confirmation, web-PKI TLS identity with first-view pinning); TLS root pin rotation via `authorityTlsRoots` in views and `NESSA_ENTERPRISE_NEXT_TLS_ROOT` (D3, ENT-1c-iv, ENT-1c-vi); ENTORG-023 rewritten |
| 5 | Max age has three owners | `OrgRow.leave_due_at_ms` stamped at the Leave/RemoveOrg commit (ENT-1c-i); `leaving()` returns it and `LeaveFinisher` holds no max age (ENT-1c-vii); D4; control `DueStamped`; scenario due-kept-when-max-age-changes |
| 6 | AuthorityLeaveFinish guards the wrong quantity; `sign_view` has no epoch | Model now has `ReadView`/`SignView` and invariant `NoFreshJoinedAtFinish` (ENT-1c-i); decision: bounded through the due margin (issue time taken before the read, margin 2·CLOCK_SKEW_MS with its derivation), not by fencing the signer, with the reason; findings 13-14; controls `StampAtRead`, `MarginIs4S`, and each control's cfg must reach its breaking trace |
| 7 | Lane; JoinTarget undefined | #2341 described (finding 2, section 2); `JoinTarget` and `JoinAnswer` fully defined with their mapping in ENT-1c-v, and the files ENT-2d edits listed there |
| 8 | Ordering: v depends on iv | Diagram and table in section 2: ii → ii-b → iii → iv → v → vi; `AuthorityAddress` defined in ii-b and made an `AuthorityCalls` input in iv |
| 9 | D8 mismatch with `InProcessApply` | `AuthorityCalls` answers `unavailable` for a holder lost after lookup (ENT-1c-ii, ENTORG-021 scenario holder-gone-after-lookup-unavailable); client mapping and D8 restated; finding 16 |
| 10 | rotate-key with standbys | Every serve replica must be stopped, `lead_now` (ENT-1c-viii, D5, with `UntilFree` as the alternative); Depose step between Ask and Rotate; `authority_audit` appends fenced, invariant `DeposedNeverAudits`, control `AuditFenced` |
| 11 | Identity-env ban applies to the gateway, not serve | Removed from serve and ENTORG-025 (ENT-1c-vi); scenario moved to ENT-2d (section 7) |
| 12 | Scope gaps: watch, HTTP statuses, audited re-arm | `watch(org)` deferred with reasons and a contracts §5 edit (ENT-1c-v); serve's HTTP table for the stand-in's 400/401/403/500 (ENT-1c-vi, finding 17); the finisher checks due-ness before `decide` and the refusal stays audited (ENT-1c-vii, finding 15), scenario finisher-never-audits-not-due and an eval control |
| — | Rev 1 named `OrgEntry.statement_keys` | Corrected to `OrgRow.keys` / `OrgEntry.keys` (finding 8) |

## 10. Rev 4 (contracts PR ENT-1c-c, 2026-12-18): contracts.md is now the authority; where it differs from this plan, it wins
- `admin_intent(enterprise, audience, change, expectedRevision)` (tag `nessa-enterprise-admin-intent/v1`); step 6 also requires the admin to be an Active member of the relaying organization (`via`).
- Two wire codes: `unauthenticated` (proof) and `session_invalid` (admin ID token). Product: session_invalid -> enterprise_sign_in_required; unauthenticated -> enterprise_unavailable.
- Invite answer `invite` is an `InviteRef`; views carry `invites` (refs) and `authorityTlsRoots`; withdraw names the ref, AuthorityCalls resolves it.
- One answer mapping table (contracts §5) incl. the admin relay column; feed maps refusals/unauthenticated to Unreachable.
- D9 -> ENT-3a (durable of-one, ENT-3 thread). D10 -> ENT-2d. `enterprise.repin { token }` (ENT-2d) for missed TLS root rotations.
- Enterprise-admin person methods are `enterprise.person.*`; org `person.remove/restore` stay (membership).

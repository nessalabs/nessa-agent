# Brief: continue the enterprise backend in nessa-agent

You are taking over the backend half of **issue #1884 in `nessalabs/nessa-agent`, "enterprise above organizations"**. Everything you need is in the repository. The files this brief names under `docs/design/enterprise-layer/handoff/` are on branch **`claude/project-thread-84428y`**, which also holds the work in progress for the next piece. Start from that branch.

## 0. Before anything else: your own work, and where you push

- **If you already have enterprise work of your own, push it first** to branch **`enterprise/gemini-wip`**, and open a **draft** pull request against `main` titled `ENT-n: <summary>` (draft, not ready). Then read this brief and fold your work into the plan below.
- **Never push to `main`.** Put each piece on its own branch named `enterprise/<piece>`, for example `enterprise/ent-1c-iii`, and open each pull request as a draft against `main`. Saurav (repo owner, GitHub `Varuas37`) merges.
- A pull request's title starts with its stream id (`ENT-1:`, `ENT-3:` …). The phase lane check reads the title (§6).

## 1. The goal

Nessa is a desktop app plus gateways. An **organization** is one gateway deployment with its own registry, members, roles, teams, keys and audit. The goal is an **enterprise above organizations**, shaped like Slack Enterprise Grid:

- The enterprise owns **identity**: person id, sign-in bindings, email, name, standing, and the sign-in source.
- Each organization keeps its **membership and roles**, teams, content, keys, budgets and audit, plus its own rule: Listed or Hidden, and sharing in and out.
- People are searchable across the enterprise by default; an organization can hide.
- An **enterprise authority** (a second service) holds the enterprise record and sends each organization a **signed view** of what it may see.
- An organization that isn't in an enterprise is an **enterprise of one**, embedded in its gateway.

## 2. Decisions already made by Saurav (don't reopen)

- Camp A, the Grid shape above. Alpha means **no migrations and no compatibility shims**: old stores reset.
- View max age is 10 minutes. Hiding affects discovery only. Enterprise admins rename and remove people. Team shares exist from the start. The product name is "Enterprise". The authority is the second service on the first AWS stack. Hosting is self-host only for now.
- **Invite trust is TOFU.** The invite token is unsigned and carries the authority address, the current view key and the TLS root. Both admins' screens show a short fingerprint they may compare; comparing is optional.
- Admin changes travel as an **ID token whose OIDC `nonce` is `base64url(admin_intent(...))`**: one token is good for one change at one revision.
- **`docs/design/enterprise-layer/contracts.md` wins** over any plan file when they differ.

## 3. How the repository wants work done (required)

Read `AGENTS.md` and `CODING_STANDARDS.md` first; they are binding. The rules that matter most here:

1. **Plan before code.** Model the behaviour as a state machine (states, events, one owner per fact, stale async results dropped by version). Write a **TLA+ model** under `docs/state/tla/services/enterprise/` with a page under `docs/state/services/enterprise/`. Add **negative controls** as probes in `scripts/state-docs/probes/*.mjs`, registered in `scripts/state-docs/probe-models.mjs`. Every control must break only its own rule, and every model must stay **under 2,000 distinct states**. That includes each control's run after the probe runner removes the broken rule (`unchecked` must be empty). State each rule over what the honest party sent or the record's truth, **never over the check's own inputs**.
2. **Feature rules before code.** Every rule lives in a `design/features/enterprise/<feature>.md` file with an id such as `ENTORG-022` and its required scenarios. Rust evidence is test names `spec_<rule>_<scenario>` or `prop_<rule>_<n>`, run by `cargo nextest --profile spec`. CI runs `scripts/spec-evidence.sh`.
3. **No prose comments** in source, tests or scripts, and no `//!` lines. Check with `node scripts/source-comments.mjs check --base origin/main`. A `mod.rs` holds declarations only.
4. **Policy goes through Cedar** (`crates/nessa-enterprise/src/infrastructure/cedar/`). Proving *who* calls is plain Rust; deciding whether they *may* act is Cedar's. The domain layer has no serde and no I/O.
5. Gateway application code may not import nessa-enterprise infrastructure (`node scripts/check-architecture.mjs`).
6. The wire schema and vectors are **generated**. Edit `scripts/enterprise-protocol/{schema,vectors}.py`, run `python3 scripts/enterprise-protocol/generate.py`, and never hand-edit `protocol/enterprise/*.json`. Each schema bound has an owning Rust constant (`crates/nessa-enterprise/tests/wire.rs`).
7. Every feature is exercised by the eval or stress suite (`verification/eval/`) before it merges.
8. Review loop: an authority review ("who already owns this fact?"), then a local review, then Codex (comment `@codex review` on the pull request). After three rounds that still find issues, stop patching and fix the structural cause.
9. No screenshots in pull requests. Write pull request bodies with the template headings in `.github/pull_request_template.md`.
10. Before code changes are done, update the affected state pages and advance their `sourceRevision` (the `nessa-docs` skill, `docs/state/authoring.md`).

## 4. What is already merged (main)

| PR | What |
|---|---|
| #1913, #2297 | E0a/E0b: crate `nessa-enterprise`, domain, `decide`, the wire, Cedar |
| #2307 ENT-1a | SQL stores (SQLite, Postgres), one write row, codec |
| #2326 ENT-1b | rotating view signer, `PinnedKeys`, rotation chain |
| #2308, #2316, #2338 ENT-2a/b/c | organization link: carry on leave, gateway `ViewCache`, publication, `org.policy.*`, publish before leave |
| #2343 ENT-1c-i | leave finisher rules (finish only strictly after `leave_due_at_ms`) |
| #2348 ENT-1c-ii | `AuthorityCalls`: the one owner that turns a wire call into an authority call for a `Caller` |
| #2349 ENT-1c-c | **contracts** every remaining stage builds against |
| #2352 ENT-1c-viii-a | authority audit records every key rotation with who asked |
| #2355 ENT-1c-ii-b | **caller proof**: `CallerProof`, `caller_proof_bytes`, `claim`, `admin_intent`, shared vectors, model `CallerProof` (rule ENTORG-027) |
| #2356 ENT-5 | directory: `directory.search`, `directory.teams` |
| #2333 ENT-6b | read-only Settings › Enterprise in the desktop app |
| #2351 ENT-6b | desktop join, invite, people and admins screens, behind the `EnterpriseAdmin` port and hidden until each backend method lands |

## 5. Remaining work, in order

```
ENT-1c-iii ─▶ iv ─▶ v ─▶ vi ─┬─▶ vii leave finisher
   (wire+check)  (invite) (client) (serve) ├─▶ viii-b rotate-key command
                                    └─▶ ix eval cutover (needs vii, viii)
ENT-3a ─▶ 3b ─▶ 3c ─▶ 3d          (3c's served sign-in needs ENT-1c-v + vi)
ENT-4 PR1 (after ENT-3) ─▶ PR2
ENT-2d join (needs the iv token shape) ─▶ desktop wiring per method (§5.9)
```

These can run in parallel: the ENT-1c chain, ENT-3a and ENT-3b, and planning ENT-4 (its code merges after ENT-3). The detailed per-piece plan is `docs/design/enterprise-layer/handoff/ent-1c-plan.md`, one section per piece. Its "§10 Rev 4" says contracts.md wins.

### 5.1 ENT-1c-iii: the wire carries the caller proof, and serve checks it

**Already on branch `claude/project-thread-84428y`**, in one work-in-progress commit on top of main:
- Every request frame has a required `proof: { statement, nonce }`. The acceptance's own `proof` field is gone.
- The request digest is SHA-256 of the canonical frame without `proof` (`infrastructure/caller_proof.rs::request_digest`), with vectors `requestDigests` checked in Rust and Node.
- `MAX_SESSION_BYTES` is 8 KiB. New wire codes `unauthenticated` and `session_invalid`.
- A bind answers `{ kind: bound, person, revision }`, and `Authority::bind` returns the revision. The gateway still ignores the revision; ENT-3 owns the admit gate.
- nessa-auth has `org_statement::accept_enterprise_call`.
- The application ports `CallerCheck` and `AdminSessions` are in `crates/nessa-enterprise/src/application/caller.rs`.
- The adapter is `crates/nessa-enterprise/src/infrastructure/served/caller.rs`, `ServedCallerCheck::for_term`. It checks in the contract's order: statement, then a key the store holds for the organization (for a join, the key of the joining organization's enterprise of one, never `acceptance.keys`), then the claim, then the nonce seen set (one set per term), then the admin session. An admin resolves by binding in the record that holds `via`, and must be Active and a published member of `via`.
- The eval stand-in sends a placeholder proof and ignores it.

**Still to do:**
- Spec tests `spec_entorg_022_*` in `crates/nessa-enterprise/tests/served.rs` for these scenarios: no-proof-refused, proof-for-another-request-refused, proof-on-another-channel-refused, proof-for-another-authority-refused, proof-expired-refused, proof-unknown-key-refused, statement-for-another-org-refused, nonce-replayed-refused, join-signed-by-held-of-one-key, join-signed-by-acceptance-key-refused, join-without-held-of-one-refused, admin-token-for-other-change-refused, admin-session-other-issuer-refused, admin-not-member-of-via-refused, replayed-write-after-new-term-unchanged.
  - Sign statements with `nessa_auth::adapters::pairing::NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([seed; 32])))`, wrapped in a `StatementSigner`, as in `crates/nessa-gateway/tests/product/socket/subscriptions/guests.rs`. Add `zeroize = "=1.9.0"` as a dev-dependency.
  - Use a fake `AdminSessions`.
- Rule **ENTORG-022** in `design/features/enterprise/enterprise-membership.md`, with the text from `ent-1c-plan.md`'s ENT-1c-iii section.
- contracts §6: the bind answer, and the two new codes in the code list. Add `served/caller.rs` to the `sources:` of `docs/state/services/enterprise/caller-proof.md`.
- **Deferred to vi:** the real `AdminSessions` adapter over `nessa_auth::adapters::oidc::OidcVerifier`, with an expected-nonce argument and `iat` within 10 minutes.
  - `crates/nessa-auth/src/adapters/oidc/` belongs to phase **P2-4** in `docs/design/logical-gateway/phases.json`. An ENT-1 pull request can't touch it until a separate **`P2-0:`** pull request adds `"P2-4"` to ENT-1's `consumes`, and that one merges first, because the lane check reads `phases.json` from the base.
- **Deferred to v:** `encode_request`, checked by decoding back.

### 5.2 ENT-1c-iv: invite token and TLS root pins
`domain/invite_token.rs` (pure): its shape, `pins()`, and `fingerprint()`, the one owner of the string both admins compare. Encode and decode it strictly in the wire. It has no signature.

`AuthorityCalls` takes `AuthorityAddress` at construction. The invite answer `{ kind: invited, revision, invite, token }`. `EnterpriseView` gains `authorityTlsRoots` (1 or 2 entries).

Rule ENTORG-023 and its scenarios are in the plan.

### 5.3 ENT-1c-v: the served client
One `ServedAuthority` adapter implements the gateway's `AuthorityFeed` + `AuthorityApply`, answering `Committed | Unchanged | Refused | Busy | Unreachable`. It maps answers with contracts §5's one table, admin relay column included.

`InProcessApply` and `InProcessFeed` become thin adapters over `AuthorityCalls::answer`. The client signs each call's caller proof.

### 5.4 ENT-1c-vi: `nessa enterprise serve`
- Mutual TLS: client roots from `NESSA_ENTERPRISE_CLIENT_ROOTS`, the channel is the client leaf's SPKI hash, and the public origin is the `CallerCheck` audience.
- The SQL store and the leader lease. A new term gets a new `ServedCallerCheck`.
- The OIDC `AdminSessions` adapter, after the lane PR.
- The `found` command: `--first-organization-name` issues the first invite.
- `nessa enterprise invite`.

### 5.5 ENT-1c-vii, viii-b, ix
- **vii, the leave finisher:** serve finishes a leave, authority-only, no sooner than `max_age_ms` after the Leave or RemoveOrg commit. Model `AuthorityLeaveFinish` already exists.
- **viii-b, `nessa enterprise rotate-key`:** every serve replica must be stopped first. The audit owner is already merged.
- **ix, eval cutover:** the eval world runs the real `serve`, and `crates/nessa-enterprise/src/bin/eval_authority.rs` is deleted.

### 5.6 ENT-3: lift identity into the enterprise
Branch **`claude/project-thread-4uiral`** (pushed, head 7578cd71) holds four models: `IdentityLift`, `SignInCatchUp`, `PersonFacts` and `OfOneRestart`. The plan is `docs/design/enterprise-layer/handoff/ent-3-plan.md`.

**Restart at its last section, "Review round 4".** That round is open, with 5 majors not yet fixed:
- **M1:** `IdentityLift`'s truth restates the guard.
- **M2:** listing carried people as membership rows breaks `visitor.rs` `is_member` readers.
- **M3:** `SignInCatchUp`'s `behind` contains `~caught`.
- **M4:** the key check cites the wrong function. Model rotation plus a keyring restore.
- **M5:** 3a lacks the members check.

The structural cause the review names: rule ghosts are built from the model's own definitions instead of contracts.md facts, and the trace lists writers but not readers.

The pull requests are 3a, 3b, 3c and 3d. Section 6 of that plan says what each builds and why main keeps one writer at every step.

### 5.7 ENT-4: visitors and cross-org shares
- The PR 1 plan (rev 4) is `docs/design/enterprise-layer/handoff/ent-4-pr1-plan.md`, with its latest review in `ent-4-pr1-review-4.md` (1 blocker, 2 major, 8 minor).
- The models are in `docs/design/enterprise-layer/handoff/ent-4-models/` (`VisitorEndRace`, `VisitorWindows`, `VisitorAgeTimer`, `VisitorGateCache`). All hold, and every control breaks its rule. Move them under `docs/state/tla/services/enterprise/` with pages when you build.
- **Blocker:** the plan must say a visitor never enters the shared connection loop (`serve_authenticated` in the gateway socket). That loop opens vault, issues, workspace windows, browser agent pushes and the terminal hub before it admits any frame. Give visitors their own loop.
- PR 1 merges after ENT-3, because tests that name a person need `PrincipalId` = `PersonId`.
- It also owns the follow-up "a team newly asked for by an offer reaches the enterprise only at the next registry write".

### 5.8 Directory follow-ups (#2356, merged)
- The cursor is the view revision plus the name plus the person id. A later page is refused `directory_cursor_stale` when a matching person changed after the cursor (model `DirectoryPaging`).
- Open items:
  - The cross-org directory eval waits on ENT-1c-v and ENT-2d.
  - Moving the paired-device refusals into Cedar (5 methods) is a deferred, separate change.

### 5.9 ENT-2d (join) and wiring the desktop screens
- ENT-2d, the organization join over the served authority, needs the invite token shape from iv.
- Desktop pull request **#2351** (ENT-6b screens for join, invite, people and admins) is **merged**. Its screens sit behind the desktop `EnterpriseAdmin` port and stay hidden until each backend method lands.
- The desktop step for each method: when its gateway method lands (ENT-2d for join and invite, ENT-3 for people and admins), wire the `@nessa/client` adapter behind `EnterpriseAdmin` for that method and show its screen. `enterprise.prepareAdmin` also needs the admin sign-in: a fresh ID token whose nonce is the change's intent (§2). Follow `docs/design/enterprise-layer/contracts.md` §7 for each method's shape.

## 6. Lanes

`docs/design/logical-gateway/phases.json` assigns paths to phases. A pull request titled `ENT-1:` may only change paths owned by ENT-1 or by a phase it consumes (`scripts/architecture/phase-table.mjs`). Lane changes go in their own `P2-0:` pull request and merge first.

ENT pull requests never touch `.github/workflows/store-contract.yml`.

## 7. Local setup

- Rust: share one target dir and turn off incremental builds, or the disk fills: `CARGO_TARGET_DIR=<repo>/target CARGO_INCREMENTAL=0`.
- Node: `CI=true pnpm install --frozen-lockfile`. The pre-push hook (`scripts/push-plan.mjs`) needs `node_modules` present and runs rustfmt and clippy on the crates you changed. Run `cargo fmt` before pushing.
- Postgres tests run only with `NESSA_POSTGRES_URL=postgres://postgres:postgres@localhost:5432/postgres`; otherwise they are silently skipped.
- TLA+: TLC 1.7.4 through `nessa-docs`. Set `NESSA_DOCS_ROOT=<nessa-docs checkout>`.
  - Write a model's receipt: `node scripts/state-docs/check.mjs --models --write --page=<page-id>`.
  - Run the controls: `node scripts/state-docs/probe-models.mjs --jobs=2 --page=<page-id>`.
- Five `nessa-auth` `owner_phone` tests fail in some sandboxes on main too (they assume a non-root user). They aren't yours.

## 8. How to verify a piece

```
cargo clippy -p nessa-enterprise -p nessa-auth --all-targets -- -D warnings
cargo test -p nessa-enterprise                 # plus the crates you touched
python3 scripts/enterprise-protocol/generate.py --check
node --test scripts/enterprise-vectors.test.mjs
node scripts/source-comments.mjs check --base origin/main
node scripts/check-architecture.mjs
NESSA_DOCS_ROOT=... node scripts/state-docs/check.mjs
NESSA_DOCS_ROOT=... node scripts/state-docs/probe-models.mjs --page=<your page>
npx prettier --check <changed ts/mjs/md>
```

Eval: `verification/eval/` (`pnpm eval:*`). The enterprise tier needs `cargo build -p nessa-enterprise --features eval --bin nessa-enterprise-eval` until ix deletes the stand-in.

When a piece is green, push its branch, open a draft pull request against `main`, and comment `@codex review`. Report to Saurav what is done, what is not, and anything you couldn't decide.

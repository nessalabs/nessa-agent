# Enterprise remaining: one authority set (rev 4)

This file is the contract for phases P2-5, P2-6, P2-H, P3-1, P3-2 and P3-3. Every type, port, contract case, table, wire rule and Cedar policy those phases build against is written out here in full. Nothing is delegated to another document. It includes every resolution of `review/round1.md`, `review/round2.md` (R2-B1, R2-M1 to R2-M11, m1 to m10) and `review/round3.md` (R3-M1 to R3-M5, m1 to m6), and the lead's calls on rounds 2 and 3. It is based on nessa-agent main `0b31097c1`.

The planning folders `p2-5/`, `p2-6/`, `p2-h/` and `piece3/` are **superseded**. They are kept only as a record of how the design was reached. A thread never builds from them. Where they differ from this file, they are wrong.

The P2-0 contracts PR (PR B) copies this file to `docs/design/logical-gateway/enterprise-contracts.md`, a directory P2-0 owns. From then on, the repo copy is the authority. Briefs and PRs cite it by section (§n). A phase that changes a contract changes that file in the same PR.

## 0. Fact -> authority

Each fact has one writer. Everything else reads it and keeps no copy of its own.

| Fact | Authority (the one writer) | Where | Readers |
|---|---|---|---|
| Lease term: epoch | `DeploymentLease` (P2-2). A restore writes the restored lease at `grant.epoch` through `adopt_restore` (§13) | `d_<D>.deployment_lease.epoch` | every fence, `LeaderRoute`, egress `EpochView` |
| Lease term: store incarnation | Three writers, each making a fresh random value: (1) the column default at schema creation, which also covers `DeploymentAdministration::recreate` because it recreates the schema; (2) `DeploymentAdministration::adopt_restore` (P2-H); (3) a local `BackupRestore`: its accept step (`restore_command.rs`, edited by P2-5 thread 5.0), and its install before the first database is replaced (`serving_restore.rs`). A host update that is rolled back removes the file from the copy it puts back (`host_install/infrastructure/files.rs`), so writer (1) makes the next one. Locally, writer (1) is `LocalLease`, which writes a random value when the file is absent. P2-5 thread 5.0 adds the column and the file. Nothing else writes it: `scripts/architecture/store-owners.mjs` ("a new store incarnation") refuses any other file that calls `fresh_incarnation`, `write_fresh_incarnation` or `adopt_restore`, or writes the column. | `d_<D>.deployment_lease.store_incarnation`; locally the file `<namespace>/deployment.incarnation`, beside `deployment.epoch` (§1.1) | leader (`LeaseGrant.store`), token mint, egress `EpochView`, runner adopt, `InstanceKey`, `u_<D>` keys, the places clients follow from |
| Who pays a turn; its budget accounts; initiator; owning group; origin kind | leader at turn admission, as `TeamTurnFacts` inside `HostTurnFacts` | turn record (`InvocationRecord.host_facts`, fenced event store) | token mint, successor turn (copied unchanged), audit. The egress reads them only through token claims |
| Which providers a team or the org has a key for | leader, through `modelAccount.setKey/clearKey` | `team_profiles` store, document `model_accounts` of the org | leader at turn admission |
| Provider key material | leader, through `modelAccount.setKey` | `SecretStore` org scope, subject `model-key:<group>:<provider>` | egress `ModelKeys` (read-only) |
| Ledger row (the spend of one upstream request) | `nessa-model-egress` only | `u_<D>.model_usage`, primary key `request_id`; locally the table `model_usage` in `<namespace>/egress/ledger.sqlite` (§3) | `modelUsage.list`, `usage.summary` (P3-3), stress |
| Cost limits | leader, through `budget.set/remove` -> `CostLimitStore` | `u_<D>.cost_limits` (plus a version bump on `budget_accounts`) | egress `admit`, inside the account lock |
| Budget counters (settled and reserved, per account and period) | egress `admit`/`settle`, in the same transaction as the row. Every applicable account is booked, whether or not it has a limit (§5) | `u_<D>.budget_accounts` | `budget.list`, `usage.summary`; invariant `CountersMatchLedger` |
| Budget refusal of a turn | egress `admit` | `u_<D>.budget_refusals`, keyed with `store_incarnation` | leader records it on the turn (`SessionChange::TurnOutcome`) and ends the turn with `budgetExhausted` |
| Turn revocation | leader | `u_<D>.turn_revocations`, keyed with `store_incarnation` | egress, inside `admit` |
| The local egress file (every `u_<D>` table of a local deployment) | `composition/egress.rs` creates and opens it; no other module opens it. No restore writes, copies or deletes it, and the backup inventory does not include it. It is deleted only with its namespace | `<namespace>/egress/ledger.sqlite`, outside the live root of a local restore (§3, §13) | the local egress |
| The egress's cached term for a deployment | that egress's `EpochView`, read from the lease row (hosted) or the term files (local). It drops the cached term on a `ChangeNotify` wake on the deployment's lease scope and reads it again before it forwards for that deployment (§2.1) | egress memory, at most one lease TTL old | the token check (§8) |
| Prices | the catalog snapshot's price book (`catalog/model-prices.json` plus the override's rows), carrying `price_version`; each team turn names it by digest and the egress reads `<namespace>/catalog/prices/<digest>.json` | file in the namespace, written by the gateway before the turn starts | egress `PriceTable` for that turn. Stress steps recompute from the same file, as a check, not a second authority |
| Agent launch values | `nessa_agent_launch::spec::launch_spec` (pure) | code | leader (sends it), runner and local launcher (execute it unchanged) |
| Codex config delivery | `nessa_agent_launch::spec::CODEX_DELIVERY` (`ConfigFile`), settled by the pinned Codex ACP 1.12.0 test. `launch_spec` copies it into `SessionSettings::Codex.codex_delivery`; the file's text comes only from `nessa_agent_launch::spec::codex_config_file` | code | runner, local launcher, scripted agent |
| Agent native state in a sandbox | runner | `/var/lib/nessa-runner/native/<agent>` (in the snapshot) | the next run's copy-in to `/var/lib/nessa/agents/<agent>` |
| Agent profile; chat -> profile binding | leader | registry doc `agent-profiles/<org>`; `conversations.profile_id` | turn admission (re-read at every turn), relay admission |
| Team connector (non-secret) | leader | registry doc `connectors/<org>` | relay, desktop, the sandbox egress allow set |
| Connector token, generation, refresh claim | leader, fenced CAS | `SecretStore` org scope, subject `connector:<id>` | relay bearer |
| Pending consent (attempt nonce, PKCE verifier, starting browser session, exchanged token awaiting confirmation) | the leader that opened the attempt, in memory only. The first callback carrying the nonce ends the attempt, and so does the first arrival at the confirm page (§2.4) | leader memory | callback delivery, the confirm page |
| GitHub installation token | `GithubInstallationTokens` on the leader, minted from the org's own App key | leader memory, until exp - 5 min | relay; `gitCredential.mint` |
| Sandbox lifecycle, generation, instance | `SandboxController` on the leader, via `SandboxStore.apply` | `d_<D>` sandbox tables | environment, view projection, sweep |
| Whether an instance really runs | the provider (`SandboxProvider::state`) | provider | controller only |
| Runner's adopted term; its live runs | runner | runner memory | leader, via `adopted`/`started`/`exited` |
| Sandbox egress allow set | leader, derived per conversation: `nessa_sandbox::egress::DEFAULT_HOSTS` plus the host of each GitHub App connector attached to the bound profile, each candidate passing Cedar `sandbox.egress` (§14). No one edits it (recorded decision 15) | derived, not stored | runner CONNECT proxy (receives `egressPolicy`) |
| Sandbox root CA key | `nessa deployment import-sandbox-ca` (P2-H thread H-B) is the only writer | `SecretStore` cell scope, subject `sandbox-root-ca`, sealed with the cell KMS key that `NESSA_CELL_KMS_KEY_ID` names, through the cell-scope `KeyWrap` that P2-3 is asked for (§18) | `WorkloadIssuer` (signs); egress trust store (public certificate only) |
| Sandbox workload certificate | `WorkloadIssuer` (P2-6) | issued per `InstanceKey`, delivered only in `adopt` | egress mTLS check |
| The origin this deployment answers to | `ServedOrigin`, from `NESSA_PUBLIC_ORIGIN` | env, written by the AWS stack's boot script (§12) | every route, CSP, cookies, bearer rule, `deployment check` |
| Which deployments a cell serves | `TenancyStore::put` (P3-1) | `c_<cell>.org_tenancy` | `DeploymentHost` |
| Which cell serves a deployment | `PlacementStore` (P3-2) | control plane `cp.*` | router (cache through `PlacementFeed`), cell (421) |
| Phase -> files | `phases.json` (P2-0) | `docs/design/logical-gateway/phases.json` | `phase-table.mjs` |
| Product wire not yet served | `pending-wire.json` (P2-0). The PR that builds a handler moves that handler's entries out; nobody adds to it (§15) | `docs/design/logical-gateway/pending-wire.json` | the owning phase's first PR |
| Stress step names and assertions | the phase that owns the step file | `phases.json` row `stress` | stress harness |
| Whether a phase is finished | the PR that finishes it, which sets its row's `done: true` | `phases.json` row `done` | `phase-table.mjs` (`doneViolations`, §16) |

The leader also writes into `u_<D>` without a leader fence: `CostLimitStore` (on `budget.set/remove`) and `TurnRevocations::revoke`. This is a recorded decision (§17 decision 18), and a deposed leader's write there is harmless. A `CostLimitStore` write is a compare-and-set on the limits revision and idempotent on its request id, so a zombie's write either applies an admin's own change once or is `Stale`. A revocation is keyed by its run's `(store_incarnation, conversation, turn, run_epoch)`, so a zombie can revoke only a run of its own term, which is already dead.

## 1. Shared types (exact Rust; crate and file; owning phase)

### 1.1 Lease term (P2-0; `crates/nessa-deployment/src/domain/term.rs`, landed in PR B)

```rust
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct StoreIncarnation([u8; 16]);
impl StoreIncarnation {
    pub fn from_bytes(bytes: [u8; 16]) -> Self;
    pub fn as_bytes(&self) -> &[u8; 16];
    pub fn parse(text: &str) -> Result<Self, IdentityError>;  // lowercase hyphenated UUID only; else IdentityError::NotAnIncarnation
    pub fn prefix8(&self) -> String;                           // first 8 hex digits, used in InstanceKey
}
impl std::fmt::Display for StoreIncarnation { /* lowercase hyphenated UUID text */ }

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct LeaseTerm { pub store: StoreIncarnation, pub epoch: Epoch }
```

Both are re-exported from `nessa_deployment` beside `Epoch`. The name is `LeaseTerm` because `application::leadership::Term` already exists. There is no `uuid` dependency: the value is 16 bytes. `IdentityError::NotAnIncarnation` displays "store incarnation must be a lowercase hyphenated UUID".

P2-5 thread 5.0 then edits P2-2 files, which it may do because P2-5 consumes P2-2:
- `crates/nessa-deployment/src/application/lease.rs`: `pub struct LeaseGrant { pub replica: ReplicaId, pub epoch: Epoch, pub ttl: Duration, pub store: StoreIncarnation }` and `fn term(&self) -> LeaseTerm`.
- `crates/nessa-postgres/src/lease.rs`: the `LEASE` component goes to version 2. It adds the column `store_incarnation uuid NOT NULL DEFAULT gen_random_uuid()` and a read-only `read_term() -> Option<LeaseTerm>`, which the egress `EpochView` uses. The existing `incarnation bigint` column stays: it is the replica's incarnation.
- Locally the term is two files in the serving namespace (`nessa_gateway::env::paths::namespace_directory`), both owned by `LocalLease` in `crates/nessa-gateway/src/env/namespace_lock.rs` (module `nessa_gateway::env::namespace_lock`, a P2-2 file that 5.0 edits under consumes): `deployment.epoch` (today's) and `deployment.incarnation` (new: the lowercase hyphenated UUID text, written with a random value, through a temporary file and a rename, when absent). `LocalLease`'s grant carries it as `store`. The local restore is the only other writer of `deployment.incarnation`, in its accept step and its install (§13), beside the rollback of a host update. `nessa_gateway::env::read_local_term(namespace) -> io::Result<Option<LeaseTerm>>` is the one reader of the two files (with `epoch_file` and `incarnation_file` naming them); the local `EpochView` (`nessa-model-egress::infrastructure::route_term`) calls it and parses nothing itself. There is no `deployment_term` table.
- The memory adapter gets the same field. The contract suite checks that `acquire` returns the row's store incarnation, and that only the writers of §0 change it.

### 1.2 Agent launch (`nessa-agent-launch`; stubbed by P2-0 in PR B, built by P2-5 thread 5.0)

The crate depends only on `serde`, `serde_json` and `sha2` (the fingerprint). It is the neutral home of every type that the leader, the egress, the runner and the conversation core share about a turn (m6). The PR B files are `crates/nessa-agent-launch/{Cargo.toml, src/lib.rs, src/spec.rs, src/protocol.rs}`, exactly as below. Thread 5.0 adds the functions and constants marked "5.0", and every test.

```rust
// src/spec.rs
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)] #[serde(rename_all = "camelCase")]
pub enum LaunchAgent { Claude, Codex }
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)] #[serde(rename_all = "camelCase")]
pub enum EgressProvider { Anthropic, Openai }
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
pub enum Placeholder { ModelBaseUrl, TokenHelper, Workspace, TurnHome, EgressProxy }
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)] #[serde(rename_all = "camelCase")]
pub enum LaunchPart { Literal(String), Placeholder(Placeholder) }
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct LaunchValue(pub Vec<LaunchPart>);
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)] #[serde(rename_all = "camelCase")]
pub enum CodexDelivery { ConfigFile }
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)] #[serde(tag = "agent", rename_all = "camelCase")]
pub enum SessionSettings {
    #[serde(rename_all = "camelCase")] Claude { api_key_helper: LaunchValue },
    #[serde(rename_all = "camelCase")] Codex { codex_delivery: CodexDelivery, base_url: LaunchValue, auth_command: LaunchValue,
                                               auth_args: Vec<String>, refresh_interval_ms: u64 },
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct NativeHome { pub variable: String, pub path: String }
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)] #[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentLaunchSpec {
    pub agent: LaunchAgent,
    pub version: String,
    pub executable: String,
    pub arguments: Vec<LaunchValue>,
    pub provider: EgressProvider,
    pub identity_environment: BTreeMap<String, LaunchValue>,
    pub runtime_environment: BTreeMap<String, LaunchValue>,
    pub removed_credentials: Vec<String>,
    pub session: SessionSettings,
    pub native_home: NativeHome,
    pub copy_out: Vec<String>,
    pub fingerprint: String,                    // sha256 hex of the canonical JSON of the spec with this field empty
}
// 5.0:
pub const CODEX_DELIVERY: CodexDelivery;        // ConfigFile, settled by the pinned Codex ACP 1.12.0 test (§7); read only by launch_spec
pub const CODEX_CONFIG_FILE: &str;               // "config.toml", inside native_home.path
pub fn codex_config_file(spec: &AgentLaunchSpec, at: &dyn Fn(Placeholder) -> String) -> Option<String>; // the TOML, None for Claude
pub fn environment(values: &BTreeMap<String, LaunchValue>, at: &dyn Fn(Placeholder) -> String) -> BTreeMap<String, String>; // the one resolver of an env map
pub fn process_environment(spec: &AgentLaunchSpec, inherited: impl IntoIterator<Item = (String, String)>, native_home: &str, at: &dyn Fn(Placeholder) -> String) -> BTreeMap<String, String>; // the whole process env every launcher starts the agent with: inherited minus removed_credentials, both env maps, native home
pub const HELPER_TTL_MS: u64;                    // nessa_deployment::application::DEFAULT_LEASE_TTL / 2 = 5_000, checked by a test
pub fn launch_spec(agent: LaunchAgent) -> AgentLaunchSpec;   // takes no initiator, turn, person or URL
pub fn resolve(value: &LaunchValue, at: &dyn Fn(Placeholder) -> String) -> String;
```

```rust
// src/protocol.rs: serde mirror of protocol/internal/turn-token.schema.json
pub const TOKEN_PREFIX: &str = "nt1";
pub const SIGNING_DOMAIN: &[u8] = b"nessa-turn-token/v1";
pub const TOKEN_SOCKET: &str = "/run/nessa/turn-token.sock";
pub const GIT_CREDENTIAL_SOCKET: &str = "/run/nessa/git-credential.sock";
pub const RUNNER_MODEL_BASE_URL: &str = "http://127.0.0.1:7480";
pub const RUNNER_EGRESS_PROXY: &str = "http://127.0.0.1:7481";
pub const RUNNER_NO_PROXY: &str = "127.0.0.1,localhost";

#[serde(rename_all = "camelCase")] pub enum PayerKind { Team, Organization }
#[serde(rename_all = "camelCase", deny_unknown_fields)] pub struct Payer { pub kind: PayerKind, pub group: String, pub fallback: bool }
#[serde(rename_all = "camelCase", deny_unknown_fields)] pub struct TurnAccounts { pub organization: String, pub team: Option<String>, pub person: String }
#[serde(rename_all = "camelCase")] pub enum OriginKind { Person, Grant, Agent, Resumed, Continued, Event, AutoPick, App, Internal }
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TurnTokenClaims {
    pub deployment: String, pub org: String, pub conversation: String, pub turn: String,
    pub store_incarnation: String, pub run_epoch: u64,
    pub initiator: String, pub origin_kind: OriginKind, pub owning_group: String,
    pub payer: Payer, pub accounts: TurnAccounts,
    pub provider: EgressProvider, pub workload: String, pub exp: u64,
}
#[serde(rename_all = "snake_case")]
pub enum TokenRefusal { Malformed, BadSignature, Expired, ForeignDeployment, WorkloadMismatch, IncarnationMismatch, StaleEpoch, Revoked }
#[serde(deny_unknown_fields)] pub struct HelperRequest { pub v: u8, pub provider: EgressProvider }
#[serde(rename_all = "snake_case")] pub enum HelperRefusal { NotThisTurn, NoLiveTurn, LeaderUnreachable }
#[serde(untagged)]
pub enum HelperAnswer { Token { v: u8, token: String, expires_at_ms: u64 }, Refused { v: u8, refused: HelperRefusal } }
#[serde(rename_all = "camelCase", deny_unknown_fields)]   // no tag of its own: RunnerFrame adds "type": "turnToken.mint" (§9)
pub struct MintRequest { pub request: String, pub conversation_id: String, pub execution_id: String,
                         pub run_epoch: u64, pub epoch: u64, pub store_incarnation: String, pub provider: EgressProvider }
#[serde(rename_all = "snake_case")] pub enum MintRefusal { RunNotLive, EpochMismatch, IncarnationMismatch, ModelAccountMissing }
#[serde(tag = "type", deny_unknown_fields)]
pub enum MintAnswer {
    #[serde(rename = "turnToken.issued", rename_all = "camelCase")] Issued { request: String, token: String, expires_at_ms: u64 },
    #[serde(rename = "turnToken.refused")] Refused { request: String, reason: MintRefusal },
}
```

All the types above derive `Clone, Debug, Eq, PartialEq, Serialize, Deserialize`, and the enums without data also derive `Copy, Hash`. Ids are text in this crate, so it depends on no identity crate. `nessa-model-egress` and `nessa-conversation` both use these types. Neither declares its own copy.

### 1.3 Ledger, budget, prices (P2-5; `nessa-model-egress::domain::{ledger, budget, price}`)

`nessa-model-egress` depends on `nessa-deployment` (`Epoch`, `LeaseTerm`, `DeploymentId`) and on `nessa-agent-launch`. It does not depend on `nessa-auth`, `nessa-conversation` or `nessa-sdk`. Ids are the claim text.

```rust
// domain/ledger.rs
pub struct RequestId([u8; 16]);                                     // UUIDv7 the egress mints per upstream request; never the agent's
pub struct RunRef { pub store: StoreIncarnation, pub conversation: String, pub turn: String, pub run_epoch: Epoch }
pub enum LedgerOutcome { Settled, Forfeit, RefusedBudget, RefusedKeyRemoved, ProviderRefused }
pub enum CacheTtl { M5, M30, H1, H12 }                             // closed; a provider lifetime outside it fails PriceTable::load
pub enum InputBucket { Uncached, CacheWrite(CacheTtl) }             // buckets an unsplit count can be capped at; CacheRead is never a ceiling
pub struct TokenUsage {                                             // the input buckets are disjoint: each input token is in exactly one
    pub uncached_input: u64, pub cache_read: u64,
    pub cache_write: [u64; 4],                                      // indexed by CacheTtl
    pub unsplit_input: u64, pub unsplit_ceiling: Option<InputBucket>, // Some exactly when unsplit_input > 0
    pub output: u64, pub reasoning: u64, pub server_tool_uses: u64,
}
pub enum Reported { Count(u64), Absent }                            // an absent field is never read as 0
pub struct UsageReport {                                            // what an adapter read, per provider field
    pub input_total: Reported, pub cache_read: Reported,
    pub cache_write_total: Reported, pub cache_write_by_ttl: Option<Vec<(CacheTtl, u64)>>,
    pub output: Reported, pub reasoning: Reported, pub server_tool_uses: Reported,
}
pub struct CacheRequest { pub ttls: Vec<CacheTtl> }                 // lifetimes the forwarded body selects, default ones included; empty = no writes possible
pub fn normalize(provider: EgressProvider, report: &UsageReport, request: &CacheRequest) -> Usage;   // pure
pub enum Usage { Known(TokenUsage), Missing }
pub struct LedgerRow {
    pub request_id: RequestId,
    pub run: RunRef,                                                // conversation, turn, run epoch, store incarnation
    pub provider_request_id: Option<String>,
    pub organization: String, pub owning_group: String,
    pub initiator: String, pub origin_kind: OriginKind,
    pub payer: Payer,
    pub provider: EgressProvider, pub model: String,                // the model the request body named
    pub usage: Option<TokenUsage>, pub cost: CostMicros, pub reserved: CostMicros, pub price_version: String,
    pub outcome: LedgerOutcome,
    pub admitted_at_ms: u64, pub settled_at_ms: Option<u64>,       // store clock
}
// domain/budget.rs
pub const MAX_COST_LIMITS: usize = 1024;                            // budget.list is whole up to this (x-whole, §15)
pub struct CostMicros(i64);                                         // micro-USD, >= 0
pub enum BudgetScope { Organization, Team(String), Person(String) }
pub enum LimitPeriod { Day, Month }                                 // UTC, store clock
pub struct PeriodKey { pub period: LimitPeriod, pub start_ms: u64 }
pub struct CostLimit { pub scope: BudgetScope, pub period: LimitPeriod, pub limit: CostMicros,
                       pub set_by: String, pub set_at_ms: u64 }
pub struct LimitsAt { pub revision: u64, pub limits: Vec<CostLimit> }
pub enum Admission {
    Admitted { periods: Vec<(BudgetScope, PeriodKey)> },
    Refused { scope: BudgetScope, period: LimitPeriod, period_end_ms: u64 },
    Revoked,
}
// domain/price.rs
pub struct PriceTable { pub version: String, /* per (provider, model): uncached input, output, cache_read, one rate per CacheTtl the model offers, per server tool use */ }
impl PriceTable {
    pub fn load(json: &str) -> Result<Self, PriceError>;           // schema of catalog/model-prices.json
    pub fn cost(&self, provider: EgressProvider, model: &str, usage: &TokenUsage) -> Option<CostMicros>;
    pub fn reservation(&self, provider: EgressProvider, model: &str, counted_input: u64,
                       max_output: u64, max_server_tools: u64) -> Option<CostMicros>;
}
```

The egress prices and records the model that the request body names. The profile's model is only the launch default (m7). `ModelFixedPerTurn` (TeamProfile) is a launch property on the leader, not an egress check. A request for a model with no price gets a `provider_refused` row with cost 0, and the metric `nessa.egress.unpriced_model` counts it. `reservation` is the worst case: input at the costliest input rate the request can reach (the uncached rate or the write rate of the longest lifetime it selects), plus `max_tokens` at the output price, plus server-tool fees.

#### 1.3.1 Pricing usage (one bucket, one rate)

Each input token is priced exactly once, at the rate of the one bucket it is in. Cache-write rates are total rates, not surcharges on top of the input rate. `cost` is `uncached_input × input + cache_read × read + Σ cache_write[t] × write(t) + unsplit_input × rate(unsplit_ceiling) + output × out + server_tool_uses × tool`, where `reasoning` is part of `output` and is not priced again. Rates are integer pico-USD per token (`$2.00` per million tokens is 2,000,000), so the sum is exact; it is rounded up to micro-USD once, at the end.

`normalize` turns a provider report into disjoint buckets:
- **Anthropic.** `input_tokens` excludes cache reads and writes, so `uncached_input = input_tokens`, `cache_read = cache_read_input_tokens`, and `cache_creation.ephemeral_5m_input_tokens` / `ephemeral_1h_input_tokens` fill `cache_write[M5]` / `cache_write[H1]`.
- **OpenAI Responses.** `input_tokens` includes reads and writes, so `uncached_input = input_tokens − cached_tokens − cache_write_tokens` (both under `input_tokens_details`). A request whose body selects one lifetime (`prompt_cache_options.ttl` and every `prompt_cache_breakpoint.ttl`, default `"30m"`) puts all of `cache_write_tokens` in that lifetime. A token covered by writes of several lifetimes is billed once, at the longest.
- **A missing breakdown is never 0.**
  - If a total is `Absent` (no `input_tokens`, or no `output_tokens`), the usage is `Missing`, and the row is a `forfeit` at the reservation.
  - If the total is known but its split is not, the unsplit tokens go to `unsplit_input`, capped at the costliest bucket they could be in. Examples: `input_tokens_details` absent; `cache_write_tokens` absent on a model with a write rate; a mixed-lifetime request with no per-lifetime split; `cache_creation` absent while `cache_creation_input_tokens` is present.
  - A split that sums to more than its total is treated as an absent split.
- A price row lists one write rate for each lifetime the model offers. A model that offers none (OpenAI models before prompt-cache lifetimes) lists none; its requests select no lifetime, so `normalize` puts no tokens in a write bucket. A write count above 0 on a request that selected no lifetime is an absent split, capped at the uncached rate. `PriceTable::load` refuses a row that lacks a rate for a lifetime the model offers, so no bucket is ever priced at an implied 0.

Vectors: `protocol/egress/usage-vectors.json`. The Rust `normalize` and `cost` tests run every entry. Each entry gives the provider, the request's lifetimes, the raw usage JSON, the expected `TokenUsage` (or `Missing`), a price row, and the expected cost. It includes:
- The mixed case: 1,000 input = 100 uncached + 700 read + 80 written at 30 minutes + 120 written at 12 hours, priced at 1×, 0.1×, 1.25× and 2.5× of the input rate, each bucket once.
- One case for each absent-field rule above.

Deleted from the plans: `BudgetKey`, `BudgetScope::{Shared, TeamLimit}`, `Outcome::Lost`, `ModelAccount.limit`, `BudgetLimits`, `BudgetAdmission`, `Admission.permits`, `OwnerKind` (m7: hosted refuses person-owned chats, so a ledger row always has an owning group), and the egress's own `TurnAccounts`/`PayerKind` (m6).

### 1.4 Turn facts (P2-5)

```rust
// crates/nessa-agent-domain/src/agent_execution/executions/value_objects/host_turn_facts.rs (new)
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct HostTurnFacts(Box<[u8]>);        // opaque to the SDK; written once at admission; retries and successors carry it unchanged
// InvocationRecord (crates/nessa-agent-ports/src/agent_execution/sessions/storage.rs:745) gains:
//     pub host_facts: Option<HostTurnFacts>,

// crates/nessa-conversation/src/application/team_turn.rs (new); ProfileId in src/domain/profile_id.rs
pub struct TeamTurnFacts {
    pub owning_team: GroupId, pub payer: Payer, pub accounts: TurnAccounts,
    pub initiator: PrincipalId, pub origin_kind: OriginKind,
    pub profile: ProfileId, pub profile_revision: Revision, pub agent: AgentId, pub model: ConversationModelId,
    pub prices: TurnPrices, // digest of the catalog price table the turn started on (CATALOG-008)
}
impl TeamTurnFacts { pub fn encode(&self) -> Result<HostTurnFacts, FactsError>; pub fn decode(f: &HostTurnFacts) -> Result<Self, FactsError>; }
// ConversationTurnOriginAuditRecord gains: pub attribution: Option<TeamTurnFacts>, pub steered_by: Option<PrincipalId>
// Connector call audit record: (conversation, turn, run_epoch, connector, initiator, payer), through AuditSink
```

`Payer`, `TurnAccounts` and `OriginKind` are the `nessa_agent_launch::protocol` types (§1.2). `ProfileId` is a domain value (`domain::ProfileId`, `domain/profile_id.rs`) that `agent_profiles` (5b) uses. The codec sits in `application` because the domain layer may not name serde or `nessa_deployment::application`; `Revision` is `nessa_deployment::application::Revision`. The encoding is versioned camelCase JSON with unknown fields refused; it checks the shape of each id (including the payer group and the three accounts) on encode and on decode, and refuses facts over `HostTurnFacts::MAX_BYTES` as `FactsError::TooLarge` and decides nothing about who pays (that is `model_accounts::payer`, §2.2). A successor turn keeps its predecessor's `origin_kind` (m4). When the ledger or audit needs "this turn was resumed", it derives it from the turn's `Resumption` link, never from the facts.

As built (P2-5a PR 2c-1, `design/features/gateway/team-turns.md`):
- The encoding is `nessa_agent_launch::protocol::TurnFactsRecord` (`v` 1, camelCase, unknown fields refused), the one codec: `TeamTurnFacts` adds the typed id checks, and the projection reads the same record for `ConversationMessage.turnFacts`. `ConversationTurnFacts` has no `runEpoch`: no turn record holds the epoch a turn ran under.
- Admission (`service/sharing/team_profiles.rs`): before the submission takes the chat's mode lock, the leader moves a team chat to its profile's agent (`switchAgent`) or model (`setModel`), as the sender, inside the caller's admission, only while the chat holds no work and no change is pending (checked again under the lock, after a restored chat's history is prepared), best effort (a failure is logged and the turn runs on what the chat runs), under a request id derived from the turn and the chat's and profile's agent and model (TeamProfile `Align`). The record names the agent and model the chat runs (`FactsFromSession`): a turn admitted while the chat is busy, or by a scheduled send, runs on those. `TeamTurnStart::facts` picks the payer for that agent's `LaunchAgent::provider`, before the chat is marked as owing work, and the submitter saves the facts (`Submitter::with_host_facts`). A retry the agent already has carries its live record's facts. A person's `setModel` or `switchAgent` in a team chat is refused `profile_not_usable` (Cedar `conversation.choose_runtime`, §14.2). The facts are taken from the owner and profile read again under `OwnerMoves::steady`, held until the turn record is saved.
- `TurnAccounts.team` is the owning group unless the organization's root owns the chat.
- The turn-origin audit record does not carry the facts yet.

### 1.5 Sandbox ids and spec (P2-6; `nessa-sandbox::domain::{ids, spec}`)

```rust
// crates/nessa-sandbox/src/domain/ids.rs
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct SandboxId(String);                       // "sbx-" + conversation UUID; label characters; <= 40 bytes
impl SandboxId { pub fn for_conversation(conversation: &str) -> Result<Self, SandboxIdError>; pub fn as_str(&self) -> &str; }
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Generation(std::num::NonZeroU64);
impl Generation { pub const FIRST: Self; pub fn next(self) -> Result<Self, SandboxIdError>; pub fn get(self) -> u64; }
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct InstanceKey { pub sandbox: SandboxId, pub store: StoreIncarnation, pub generation: Generation }
impl InstanceKey {
    pub fn name(&self) -> String;                                       // "{sandbox}-{store.prefix8()}-g{generation}": provider name and idempotency key
    pub fn workload_name(&self, deployment: &DeploymentId) -> String;  // "{name}.sandboxes.{deployment}.nessa.internal"
}
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)] pub struct InstanceNonce(pub [u8; 16]);
#[derive(Clone, Debug, Eq, PartialEq)] pub struct ProviderInstanceId(pub String);
#[derive(Clone, Debug, Eq, PartialEq)] pub struct SnapshotRef { pub id: String, pub generation: Generation, pub bytes: u64, pub sha256: [u8; 32] }
pub struct RunId(String);                                               // one turn run or background task inside a sandbox

// crates/nessa-sandbox/src/domain/spec.rs
pub struct SandboxSpec {
    pub image: ImageRef,                            // repository + sha256 digest, never a tag
    pub size: SandboxSize,
    pub egress: Vec<EgressRule>,                    // what the provider enforces outside the instance (defence in depth)
    pub environment: BTreeMap<EnvName, EnvValue>,   // runner bootstrap only
    pub labels: SandboxLabels,
}
pub struct ImageRef { pub repository: String, pub digest: [u8; 32] }
pub struct SandboxSize { pub vcpu_milli: u32, pub memory_mib: u32, pub disk_gib: u32 }
pub enum EgressRule { Allow { host: HostName, port: u16 } }
pub enum EnvValue { Literal(String), Secret(SecretRef) }    // Literal: public origin, sandbox id, generation; Secret: bootstrap token, workload key
pub struct SandboxLabels { pub deployment: DeploymentId, pub cell: CellId, pub conversation: String,
                           pub store: StoreIncarnation, pub generation: Generation }
// SecretRef is P2-3's SecretStore address { scope, name }. Until P2-3 lands, nessa_sandbox::domain::SecretRef has the same
// two fields, and P2-6 replaces it with a re-export when P2-3 merges.
```

As built by P2-6.0:
- `SandboxId::parse` reads a stored id back; `Generation::MAX` is 999 999 999 999, so `InstanceKey::name()` stays within one 63-byte label, and `next()` past it is `GenerationExhausted`.
- `HostName` (an exact DNS name, or one leading `*.` label) and `EnvName` (`[A-Z_][A-Z0-9_]*`) are checked at construction. `SandboxSpec::digest()` is the `spec_digest` a record keeps.
- `EnvironmentRef::OrgSandbox` (`nessa-sdk`, name `org:sandbox`) is where a team chat's lease runs. The lease view's `environment` enum in `v1.json` gains `org_sandbox` for it (a wire edit of P2-6.0).
- `EnvironmentDeclaration` (`nessa-conversation::application::environment`) gains `lease_scope: LeaseScope::{Conversation, Turn}`. Every environment on main declares `Conversation`; `OrgSandboxEnvironment` (6d) declares `Turn`, and 6d parks a `Turn`-scoped slot after each turn.

`SandboxSpec.egress` is the egress host, the public origin host and the blob host, plus the conversation's allow set at create time (§11). The runner's CONNECT proxy enforces the allow set for every turn and task; it is the authority for turn traffic. A change to the allow set between wakes reaches the provider's outside rules at the next generation's create. `EgressRule::InjectHeader` and `SandboxRef` are deleted.

### 1.6 Served origin (P2-H; `crates/nessa-gateway/src/core/served_origin.rs`)

`core/trusted_origin.rs` is folded into this module and deleted, so there is one place.

```rust
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublicOrigin { origin: Box<str> }
impl PublicOrigin {
    pub fn parse(value: &str) -> Result<Self, PublicOriginError>;
    pub fn as_str(&self) -> &str;
    pub fn authority(&self) -> &str;
    pub fn socket(&self) -> String;
    pub fn window_return(&self) -> String;
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PublicOriginError { NotHttps, NotCanonical, AddressHost, HasUserinfo, HasPath, Unparseable }
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ServedOrigin { Loopback, Public(PublicOrigin) }
pub enum BearerOrigin { Native, Cross(HeaderValue), Refused }
impl ServedOrigin {
    pub fn admits_host(&self, headers: &HeaderMap) -> bool;
    pub fn page_host<'h>(&self, headers: &'h HeaderMap) -> Option<&'h str>;
    pub fn page_origin(&self, headers: &HeaderMap) -> Option<PageOrigin>;
    pub fn bearer(&self, headers: &HeaderMap) -> BearerOrigin;
    pub fn admits_session_origin(&self, origin: &BrowserSessionOrigin) -> bool;
    pub fn socket_source(&self, page_host: &str) -> String;
    pub fn hsts(&self) -> Option<HeaderValue>;
}
```

Every reader takes it from `ProductRouteState.browser.served` / `WebApp::served`, which composition sets once from `Environment::public_origin()`:
- `PageOrigin::of` -> `served.page_origin`;
- `loopback_host` -> `served.page_host`;
- `server/entrypoint/origin.rs` and the private copy in `server/entrypoint/agents.rs` -> `served.bearer`;
- `BrowserSessionVerifier` -> `admits_session_origin`;
- `Page::content_policy` -> `socket_source`.

A host-pin layer wraps the merged router, except `/health`. `PageOrigin` keeps its shape, and its constructor becomes private to `served_origin.rs`. `Environment` reads `NESSA_PUBLIC_ORIGIN` into `public_origin: Option<PublicOrigin>`. `validate_bind_host` admits a non-loopback bind only when that is set.

### 1.7 Cells (P3-1; `nessa-deployment::application::tenancy`, `nessa-gateway::cell`)

```rust
// crates/nessa-deployment/src/application/tenancy.rs
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum TenancyState { Serving, Suspended, Gone }          // P3-5 adds Importing, Frozen when it is triggered
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OrgTenancy {
    pub deployment: DeploymentId,
    pub organization: String,                                // OrganizationId text; nessa-deployment does not depend on nessa-auth
    pub state: TenancyState,
    pub placement_epoch: Epoch,                              // the control plane's epoch this row was committed for
    pub revision: Revision,                                  // CAS; assigned by the store, ignored on a put
}
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum TenancyRefusal { Terminal, StaleEpoch, Organization, Range }
pub const MAX_COUNTER: u64 = (1 << 53) - 1;               // the wire's largest epoch and revision
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TenancyApplied { Committed(Revision), Conflict, Refused(TenancyRefusal) }
pub enum TenancyError { Unavailable(String), Corrupt(String) }
pub fn decide(stored: Option<&OrgTenancy>, expected: Option<Revision>, next: &OrgTenancy) -> TenancyApplied;  // the one rule, called by every adapter

// crates/nessa-gateway/src/cell/ (no vendor code)
pub struct Generation(u64);                                 // one per factory start, never reused in a process
pub enum Slot { Idle, Starting(Generation), Running(Generation), Closing { generation: Generation, flight: bool, runtime: bool } }
pub enum Event { Serving { next: Generation }, NotServing, Started(Generation), StartFailed(Generation), Stopped(Generation) }
pub fn step(slot: Slot, event: Event) -> (Slot, Effect);    // the one rule for a slot (model DeploymentHost)
#[async_trait]
pub trait Runtime: Send + Sync + 'static {
    fn close(&self);                                         // tells the runtime to stop; cheap; called after the host released its lock
    async fn stopped(&self);                                 // resolves once the runtime has let go of every store of the deployment; may be awaited by several callers, before or after it happened
}
#[async_trait]
pub trait RuntimeFactory<R: Runtime>: Send + Sync + 'static {   // implemented in nessa-server composition (cell.rs)
    async fn start(&self, tenancy: &OrgTenancy) -> Result<Arc<R>, StartError>;
}
pub enum Refusal { Misdirected { placement_epoch: Epoch }, Unavailable }
pub struct DeploymentHost<R: Runtime> { /* tenancy: Arc<dyn TenancyStore>, factory: Arc<dyn RuntimeFactory<R>>, one slot per deployment */ }
impl<R: Runtime> DeploymentHost<R> {
    pub async fn admit(&self, deployment: &DeploymentId) -> Result<Arc<R>, Refusal>;  // reads the row; Serving -> the runtime (started if idle); else Misdirected with the row's placement epoch (1 for no row)
    pub async fn observe(&self) -> Result<(), TenancyError>;                          // lists the rows and closes the runtime of each deployment that left Serving
    pub async fn drain(&self);                                                        // closes every runtime, refuses every request, resolves when every slot is Idle
}
// R = ChildGateway (nessa-gateway::cell::child): one gateway process per deployment, on the ports Spawner, Probe and Launches
```

### 1.8 Placement (P3-2; new crate `nessa-placement`)

```rust
pub struct PlacementEpoch(u64);                                                        // at least 1; decimal text on the wire
pub struct HostName(Box<str>);                                                         // lowercase DNS labels, no port, no trailing dot, last label not all digits, at most 253 bytes
pub type RouteAddress = nessa_deployment::RelayAddress;                                // host:port
pub struct ReplicaWeight { pub replica: SlotId, pub address: RouteAddress, pub weight: u16 }   // 0 = no new sockets
pub struct CellPlacement { pub cell: CellId, pub epoch: PlacementEpoch, pub replicas: Vec<ReplicaWeight> }
pub struct DeploymentPlacement { pub deployment: DeploymentId, pub cell: CellId, pub epoch: PlacementEpoch }
pub enum RouteKey { Deployment(DeploymentId), Host(HostName), NativeKey([u8; 32]) }
pub enum PlacementUpdate { Deployment(DeploymentPlacement), Removed { deployment: DeploymentId, epoch: PlacementEpoch }, Cell(CellPlacement),
                           Key { key: RouteKey, deployment: DeploymentId } }
pub struct PlacementSnapshot { pub deployments: BTreeMap<DeploymentId, DeploymentPlacement>, pub removed: BTreeMap<DeploymentId, PlacementEpoch>,
                               pub cells: BTreeMap<CellId, CellPlacement>, pub keys: BTreeMap<RouteKey, DeploymentId> }
pub enum RouteDecision { Forward { cell: CellId, replica: SlotId }, UnknownHost, NoReplica }
pub fn key_for_host(raw: &str, domain: &HostName) -> Option<RouteKey>;                 // pure; None = not a host name
pub fn alias_allowed(alias: &HostName, domain: &HostName) -> bool;                     // pure; false at or under the routing domain
pub fn route(cache: &PlacementSnapshot, key: &RouteKey, pick: u64) -> RouteDecision;   // pure
pub fn apply(cache: &mut PlacementSnapshot, update: PlacementUpdate) -> bool;         // keeps the newer epoch only; says whether the cache moved
pub const MAX_CELL_REPLICAS: usize = 1024;
pub enum PlacementError { Unavailable(String), Corrupt(String), Stale { epoch: PlacementEpoch }, NotFound, Taken, Full }
```

Rules of the pure functions:
- **Host to key.** `key_for_host` drops one port (1 to 5 digits, no leading zero, 1 to 65535; `nessa_deployment::RelayAddress` spells a port the same way) and one trailing dot, and lowercases ASCII letters only: a letter outside ASCII is never folded into one inside it, and an address literal is not a host name (both `None`). A host that is exactly one label under the router's routing domain is `RouteKey::Deployment(<that label>)`: the deployment id is read from the name and no table is consulted. Every other host is `RouteKey::Host`, an alias to look up.
- **Aliases.** The store that owns the bindings is built with the routing domain and refuses an alias at or under it (`alias_allowed`, answer `Taken`): names there are deployment ids. A router on that domain never looks such a host up, so an alias cannot shadow a deployment's own name.
- **Bindings.** `keys` holds only `Host` and `NativeKey` bindings. A binding names one deployment, never changes and is never removed, so it outlives its deployment's removal and the name or key is never given to another deployment. `apply` ignores a `Key` update for a key that is already bound.
- **Removal is remembered.** `removed` holds the epoch at which a deployment was last unplaced, so a late, older `Deployment` update of it is dropped. A deployment is in `deployments` or in `removed`, never both. A newer placement clears the removal.
- **Any order.** For any set of updates the authority issued, `apply` leaves the same cache whatever the order and however often each is delivered (exhaustive test in `nessa-placement/src/domain/placement.rs`; CellRouting `RouterConverges`).
- **Pick.** `route` walks the cell's replicas in order and returns the one at `pick mod (sum of weights)`. Weight 0 is never returned. `UnknownHost`: the key names no placed deployment. `NoReplica`: placed, but the cached cell has no replica above weight 0, or the cache has not heard of the cell.

## 2. Ports

Each port lists its trait, its guarantee and its contract suite. The suite runs on every adapter (feature `contract-tests`).

### 2.1 Egress (P2-5 thread 5a; crate `nessa-model-egress`)

```rust
// application/store.rs
pub struct AdmitRequest { pub request: RequestId, pub run: RunRef, pub accounts: TurnAccounts, pub reserve: CostMicros }
#[async_trait]
pub trait EgressStore: Send + Sync + 'static {        // scope u_<D>; no leader fence (the egress is its only writer)
    async fn admit(&self, a: &AdmitRequest) -> Result<Admission, EgressStoreError>;           // §5 transaction; a refusal writes its refused_budget row and budget_refusals row here
    async fn settle(&self, row: &LedgerRow) -> Result<(), EgressStoreError>;                   // row once by request_id + counters + permit removal, one transaction (§5)
    async fn rows(&self, q: &RowQuery) -> Result<RowPage, EgressStoreError>;                   // read-only, stable pages, for modelUsage.list
}
pub struct RowQuery { pub from_ms: u64, pub to_ms: u64, pub conversation: Option<String>, pub cursor: Option<String>, pub limit: u16 }
pub struct RowPage { pub rows: Vec<LedgerRow>, pub next: Option<String> }
#[async_trait]
pub trait TurnRevocations: Send + Sync + 'static {   // the leader's port into u_<D>; the leader is the only writer of revocations
    async fn revoke(&self, run: &RunRef) -> Result<(), EgressStoreError>;                     // idempotent
    async fn refusal(&self, store: &StoreIncarnation, conversation: &str, turn: &str)
        -> Result<Option<BudgetRefusal>, EgressStoreError>;                                     // reads only rows of that incarnation
}
pub struct BudgetRefusal { pub scope: BudgetScope, pub period: LimitPeriod, pub period_end_ms: u64 }
pub enum EgressStoreError { Unavailable(String), Corrupt(String) }

// application/limits.rs
#[async_trait]
pub trait CostLimitStore: Send + Sync + 'static {    // writer: the leader's budget service, on budget.set/remove
    async fn list(&self) -> Result<LimitsAt, EgressStoreError>;
    async fn put(&self, request: &str, expected: u64, limit: &CostLimit) -> Result<LimitApplied, EgressStoreError>;
    async fn remove(&self, request: &str, expected: u64, scope: &BudgetScope, period: LimitPeriod) -> Result<LimitApplied, EgressStoreError>;
}
pub enum LimitApplied { Applied { revision: u64 }, Stale { revision: u64 }, Full }   // Full: MAX_COST_LIMITS reached

// application/term.rs
#[async_trait]
pub trait EpochView: Send + Sync + 'static {         // adapter: nessa-postgres lease::read_term (hosted), <namespace>/deployment.{epoch,incarnation} (local)
    async fn current(&self) -> Result<Option<LeaseTerm>, EpochError>;   // cached at most one lease TTL; dropped on a ChangeNotify wake on the lease scope
}
pub enum EpochError { Unavailable(String) }

// application/token.rs
pub trait TurnTokenVerifier: Send + Sync {            // the deployment's DeploymentSigner public key
    fn verify(&self, token: &str, peer: &str, now_ms: u64, cached: &LeaseTerm) -> Result<TurnTokenClaims, TokenRefusal>;
}
pub trait TurnTokenMint: Send + Sync {                // leader side; signs SIGNING_DOMAIN || body with DeploymentSigner
    fn mint(&self, claims: &TurnTokenClaims) -> Result<String, MintError>;
}

// application/keys.rs
pub struct ProviderKey(Zeroizing<String>);
#[async_trait]
pub trait ModelKeys: Send + Sync + 'static {         // read-only over SecretStore org scope, subject model-key:<group>:<provider>
    async fn key(&self, org: &str, group: &str, provider: EgressProvider) -> Result<Option<ProviderKey>, EgressStoreError>;
}

// application/gateway.rs
pub struct UpstreamRequest { pub provider: EgressProvider, pub path: String, pub headers: Vec<(String, String)>, pub body: Bytes,
                             pub model: String, pub counted_input: u64, pub max_output: u64, pub max_server_tools: u64 }
#[async_trait]
pub trait ModelGateway: Send + Sync + 'static {      // one adapter per provider wire
    fn provider(&self) -> EgressProvider;
    async fn forward(&self, request: UpstreamRequest, key: ProviderKey, idempotency: RequestId)
        -> Result<UpstreamExchange, UpstreamFailure>;
}
pub struct UpstreamExchange { pub status: u16, pub headers: Vec<(String, String)>,
                              pub body: BoxStream<'static, Result<Bytes, UpstreamFailure>>,
                              pub usage: tokio::sync::oneshot::Receiver<UsageReport> }
pub enum UsageReport { Reported(TokenUsage), Missing }
pub enum UpstreamFailure { NotSent, Lost }
```

The egress request path (`application/proxy.rs`):
1. `verify` the token (§8).
2. `admit` (§5).
3. `ModelKeys::key(payer)`. If the key is missing, write a `refused_key_removed` row with cost 0 through `settle` (which frees the permit) and answer 403.
4. `ModelGateway::forward`, with the egress's `RequestId` as the idempotency key.
5. Stream the answer to the agent.
6. `settle`. Usage that arrives late, after the turn ended, the epoch changed or a restore, is still written. `Missing` writes `forfeit` with cost = the reservation. A 4xx or 5xx before any stream writes `provider_refused` with cost 0.

Routes:
- `/anthropic/v1/messages` and `/openai/v1/responses`: billable.
- `/anthropic/v1/messages/count_tokens`: token-checked, not billed, no row.
- `/openai/v1/models`: token-checked passthrough.
- Anything else: 404.

Adapters:
- `infrastructure/anthropic.rs` (Messages, SSE). Usage comes from `message_start` plus `message_delta`: `cache_creation.ephemeral_5m_input_tokens` and `ephemeral_1h_input_tokens`, and `server_tool_use.web_search_requests`.
- `infrastructure/openai.rs` (Responses). Usage comes from `response.completed.usage`: `input_tokens`, `input_tokens_details.cached_tokens`, `input_tokens_details.cache_write_tokens`, `output_tokens`, `output_tokens_details.reasoning_tokens`. The request's lifetimes come from the forwarded body's `prompt_cache_options` and `prompt_cache_breakpoint`. A field the recorded fixtures show splitting writes by lifetime fills `cache_write_by_ttl`, and its name is pinned by a fixture, never guessed.
- `infrastructure/fake.rs`: in-process; scripted usage, delays and loss.
- `infrastructure/sqlite.rs` (local, `<namespace>/egress/ledger.sqlite`, §3) and `infrastructure/postgres.rs` (hosted, `NESSA_LEDGER_DATABASE_URL`).
- `infrastructure/route_term.rs`: `EpochView`.

Contract suites:
- **`ModelGateway`.** Usage is reported for a streamed and for a non-streamed answer. A cut stream yields `Missing`, never a silent zero. Cache read, each cache-write lifetime and reasoning counts land in the right fields. An absent field reaches `normalize` as `Absent`, never as 0. Server-tool uses are counted. The idempotency key is sent. A cancelled client still drains to the usage event.
- **`EgressStore` and `TurnRevocations`.**
  - Settling twice gives one row. Settling after a revoke keeps the row.
  - Admitting after a revoke gives `Revoked`.
  - Two concurrent admits never exceed a limit while each reserve is a true worst case. A lowered limit is seen by the next admit.
  - For each account and period, `settled == SUM(cost)` (`CountersMatchLedger`), on every applicable account, limited or not.
  - A late settle lands in its admission period.
  - A refusal or revocation row of another store incarnation is ignored, by `admit` and by `refusal` (R2-M4).
  - `rows` pages stay stable under concurrent settles.
- **`CostLimitStore`.** CAS conflict gives `Stale`. Writes are idempotent on the request id. The version bump is seen by `admit`. The 1025th limit gives `Full`.
- **`EpochView`.** It never moves backwards within one incarnation. "Unavailable" is an error, never "no leader". After a `ChangeNotify` wake on the lease scope, the next `current` reads the row again, so a restore's new incarnation is seen before the next forward (§13.1 step 6).
- **`TurnTokenVerifier`.** Each `TokenRefusal` variant has a case.

#### 2.1.1 As built (P2-5a, egress crate)

Where the crate differs from the sketch above, the crate is the authority:
- `UpstreamExchange.usage` carries `UpstreamUsage { Reported(UsageReport), Missing }`: the adapter hands over the raw report and the proxy runs `normalize` with the request's lifetimes. The name `UsageReport` stays the per-field report of §1.3.
- `UpstreamRequest` carries `method`, `stream` and `model`; the reservation inputs stay in the proxy's `RequestShape` (`application/request.rs`), which reads the forwarded body. `counted_input` is the body's length in bytes, an upper bound on its input tokens.
- `PriceTable::reservation` also takes the request's lifetimes, so the input is reserved at the costliest bucket the request can reach. A price row also carries `maxOutputTokens` and `maxServerToolUses`, used when the body names no limit. The JSON reader is `infrastructure/price_book.rs::load` (the domain does not parse); `PriceTable::new` refuses an empty book and a duplicate row.
- `AdmitRequest` also carries the row's `Attribution` (organization, owning group, initiator, origin, payer, provider, model, price version), so `admit` writes the `refused_budget` row itself. The store stamps `admitted_at_ms` at admission and `settled_at_ms` at settle, on its own clock.
- One egress process holds a ledger at a time. `EgressStore::hold(ttl)` takes or renews the single `egress_holder` row (`Held::Holding`, `Held::Busy`, or `Held::Lapsed` when this process's own hold ran out), and `admit`, `settle` and `reconcile` check it inside their own transaction, refusing with `NotHolder` when the hold is another process's or has run out. `nessa egress serve` waits until it holds (TTL 10 s), renews every 3 s from the moment it holds until its last ledger write has drained, and stops serving when another process takes the hold, its own hold lapses, or renewals fail for a whole TTL. A lapsed process never takes its hold back: it stops, and the next start forfeits what it left open. Model: [EgressLedgerHold](../../state/services/gateway/egress-ledger-hold.md) (`OneEndPerPermit`, `NoOrphanUnderLiveHold`, with negative controls).
- `EgressStore::reconcile()`, run by the holder, forfeits every permit another egress process admitted (each permit names its process and keeps the row's attribution), writing the `forfeit` row at the reservation. `nessa egress serve` runs it after it holds and before it listens, so a crash between admit and settle never leaves budget reserved, and a live process's permits are never forfeited: it cannot hold the ledger while another does. A settle of the old process that arrives later is refused (`NotHolder`) and changes nothing.
- A permit's settle never depends on the caller. The proxy runs each billable request (admit, forward, settle) in its own task, so a client that goes away does not drop it, and a client that stops reading for 60 s is cut off while the provider's answer is still read to its end. A client cut off this way gets an error, never a clean end of a truncated answer. Every admitted permit is held by a guard (`Permit`) that stays armed until its row is stored (or the store reports this process no longer holds the ledger), and writes its row on every path: a refusal writes `provider_refused`/`refused_key_removed`, and a path that ends without a row (a panic) writes `forfeit`. An admit whose answer is lost (the store reports unavailable) is followed by a `provider_refused` row for its request id, which releases the permit if the admit did commit. Every ledger write is tracked (`Egress::work`); on stop the server waits at most 90 s for connections, then up to 30 s for open writes, and a write the store refuses as unavailable is retried until it lands. The upstream client has a 15 min read timeout, which ends a stalled answer as `forfeit`, and follows no redirects.
- The egress forwards only what it can price, and refuses the rest with 400 before any upstream call, writing a `provider_refused` row:
  - Body fields come from an allow-list per provider (`application/request.rs`). A body that names a key twice is `nessa_request_unreadable` (the provider and the egress could read different values). Anything else (`speed`, `fallbacks`, `inference_geo`, `container`, `mcp_servers`, `previous_response_id`, `conversation`, `prompt`, `background`, ...) is `nessa_request_unmetered`.  Anthropic `context_management` may only hold `clear_*` edits.
  - Input the body does not carry is refused (`nessa_request_unmetered`): Anthropic `url`/`file` sources, OpenAI `item_reference`, `file_id`, `file_url` and non-`data:` image URLs. Inline images (also those inside a `content` document) add 16,384 tokens each to the counted input, a non-empty `tools` adds 1,024 and each provider-defined tool another 1,024 (their schemas and prompts are not in the body), and an inline PDF or file makes the counted input the model's `maxInputTokens`.
  - The egress fixes the service tier, so every request is billed at the standard rates the price book holds: a body without `service_tier` is sent with `standard_only` (Anthropic) or `default` (OpenAI), that same value passes, and any other is `nessa_request_unmetered`. Codex's launch config sets `web_search = "disabled"`, since OpenAI's web search tool is unmetered here.
  - Every tool must be tokens-only (custom/function tools, Anthropic client tools such as `bash_*` and `text_editor_*`, OpenAI `function`, `custom`, `local_shell`, `apply_patch`) or a per-use tool the price book prices (Anthropic `web_search_*`, reserved at its `max_uses` or the row's `maxServerToolUses`); any other is `nessa_tool_unmetered`.
  - Cache markers are read only where the provider reads them (top level, `tools[]`, `system[]`, message content blocks, OpenAI input items and parts), never inside tool schemas or tool inputs. A lifetime the model has no price for is `nessa_cache_lifetime_unpriced`; an unreadable body is `nessa_request_unreadable`.
  - Answers carry only `content-type`, `retry-after`, `request-id`, `x-request-id`, `openai-processing-ms` and the rate-limit headers. `anthropic-beta` is forwarded as sent: a beta enables a billed feature only through a body field, and the body allow-list refuses those fields.
- A cache write the request did not announce is priced, unsplit, at the costliest write the model offers. A price row carries `maxInputTokens` and may carry `longContext` (`aboveInputTokens` plus a second card); a request whose input is above the line is priced wholly on that card, and its reservation uses it whenever the counted input is above the line.
- The reservation is an estimate, not a proof. The counted input (body bytes plus the allowances above) bounds what the body itself carries, but a provider can bill input the body never held: web search results, fetched pages, tool prompts, server-side loops. The ledger row always records the provider's reported usage at its real price, and spend above the limit is bounded the way `ModelEgressBudget` states it (`BudgetBound`, scenario `excess`: at most one excess per open permit). Pricing correctness is what the refusals above protect: a field that changes the rate, a tier, or a fee the price book lacks is refused, because the row could not be priced.
- A token whose run epoch is above the lease term even after a refresh is refused (`StaleEpoch`): the egress admits only at an epoch the term authority knows. The `authorization` scheme is matched without regard to case.
- `nessa egress serve` reads the turn signer's public key before it takes the ledger hold. Locally, when the signer folder has no key yet, it creates the pair the same way the gateway does (only on a missing file, one creator by a hard link of a staged file), so the gateway and the egress always meet on one key; a damaged key stops it.
- `nessa egress serve` listens only on a loopback address on `NESSA_EGRESS_LISTEN`, because there it takes every caller as the local workload; sandboxes reach it on `NESSA_EGRESS_WORKLOAD_LISTEN` over mTLS (§8 as built). Passthrough routes (`count_tokens`, `/models`) refuse a revoked turn too. Turn tokens are signed by the deployment signer in the secrets store under the turn-token signing domain, and the egress checks them with that signer's public row (§8 as built).
- The reads are their own port, `UsageRead` (a supertrait of `EgressStore`): `rows(RowQuery)` pages `model_usage` by `seq`, filtered by admission time, conversation and owning group; `accounts()` reads every account and period's `settled` and `reserved` counters (the contract suite checks `CountersMatchLedger` with it); `spend()` reads only the accounts of the periods current on the store's clock, which `budget.list` shows.
- Each `cost_limits` row keeps the limits revision that last set it (`CostLimit.revision`, the wire's `BudgetLimitView.revision`), stamped by the store like `set_at_ms`.
- A limit change's `requestId` names one command: `limit_requests` keeps the command's fingerprint (set: scope, period, amount and who set it; remove: scope, period and who removed it). A retry of the same command answers its first result; the same id with another command is `LimitApplied::Reused`, answered `invalid_request`. `CostLimitStore::replayed` lets `budget.set` answer a retry before it checks the subject again.
- One ledger holds one deployment's rows, which is one organization's. `modelUsage.list` still filters rows by the session's organization (`RowQuery.organization`); `cost_limits` has no organization column.
- Where the ledger lives has one owner, `Place` in `composition/egress.rs`, which both `nessa egress serve` and the leader's `ledger_routes` go through: locally it is always `<namespace>/egress/ledger.sqlite`, so the two never read different ledgers. `NESSA_LEDGER_DATABASE_URL` (the Postgres ledger, §3) is read only by the shared deployment's `Place`, which arrives with the hosted egress (H-B).
- Removing a limit that does not exist changes no limit and moves no revision; it is remembered under its request id at that revision, so its retry answers the same and the id cannot name another command.
- `modelUsage.list`'s `groupId` names the rows' direct owner (`owning_group_id`), except the root group, which names every row of the organization. `budget_store_unavailable` also answers when the group registry a subject check reads is unavailable.
- Every answer the handlers' tests read is checked against its `v1.json` result definition, so a hand-written wire mapping cannot drift from the schema (the generated Rust types carry wire enums such as `unsplitCeiling` as plain strings).
- The ledger schema changed after #1781 without a version bump: no release carried the egress yet, so no ledger outside a development machine has the earlier shape. A development ledger from #1781's or #1789's build is removed by hand (later changes: per-limit `revision`, `limit_requests.command`, `budget_permits.seq`).
- Locally the gateway runs the egress in-process (`egress::serve_local`, as built in P2-5a PR 2c-2b) on a loopback address it keeps in `<namespace>/egress/listen`, so one process holds the ledger; a gateway with an org sandbox provider leaves it to `nessa egress serve`, which its sandboxes reach on the workload listener. A set `NESSA_LEDGER_DATABASE_URL` is refused locally rather than ignored.
- A team-owned chat on a local gateway with no sandbox provider runs its agent on this machine through the local team host (`nessa_gateway::local_team`): its model endpoint is the in-process egress, its credential is a turn token its token helper (`<namespace>/agents/nessa-token-helper`, which runs `nessa token-helper <provider>`) asks of a per-run socket named in `NESSA_TOKEN_SOCKET`, minted only for the turn the run is bound to, as the `local:local` workload. The agent's stdin is held from the moment a new turn binds until the egress confirms the previous turn's revocation (stand-in MCP channels are not held). Its MCP servers are the ones the chat's session is offered, as for any chat here. Feature file `design/features/gateway/turn-tokens.md` TTOKEN-008..010.
- The leader's `budget.*` and `modelUsage.list` handlers (`nessa-gateway/src/product/budgets.rs`) reach the ledger through `BudgetRoutes { limits: CostLimitStore, usage: UsageRead }`, which `composition/egress.rs` (`ledger_routes`) opens at gateway start over the same local file. A shared deployment gets none until the hosted egress (H-B) opens the shared ledger, and the methods answer `budget_store_unavailable`. `budget.set` names a live team (not the root group, which is the organization scope) or a person with an active membership; `budget.remove` names any limit. `modelUsage.list` with the root group's id lists every row.
- `EpochView::refresh()` reads the lease row now. The proxy calls it once when a token's epoch is above the cached one, so a new leader's first token is not refused for up to a TTL.
- `model_usage` has a `seq` column (the page cursor) and keeps ids as text. Organization limits are stored with scope id `''`. The `seq` is taken when a request is admitted (kept on its `budget_permits` row) or, for a row written without a permit, when the row is written, so pages are in admission order. A page never passes an open permit: a row whose `seq` is above any open permit's waits until that permit ends, so a cursor never skips a row that settles late. A page that returned rows and was cut short by an open permit still carries a cursor; a page that returned no rows carries none, so a reader keeps the cursor it read with and a paging loop always moves forward. A permit stuck open under a live holder (a settle and its forfeit both failed) holds back later rows until the next holder reconciles it. A provider request id outside 1 to 256 bytes is not recorded.
- The SQLite and Postgres stores are opened only in `crates/nessa-server/src/composition/egress.rs` (`Ledger::over(SqlStore)`; `scripts/architecture/store-owners.mjs` names it). There is no `infrastructure/sqlite.rs` or `postgres.rs`.
- The local deployment name is `local` (`nessa_model_egress::LOCAL_DEPLOYMENT`), and the local egress serves plain HTTP on `NESSA_EGRESS_LISTEN`, taking every peer as `local:local`. Sandboxes reach the egress on its mTLS workload listener, which names the peer from its sandbox certificate; until the hosted egress opens the shared ledger (H-B), `nessa egress serve` still refuses to start for a shared deployment. Limit writes lock the revision row before reading it, so two writes at one expected revision give one `Applied` and one `Stale`.
- `ModelKeys` reads the deployment's secrets store through a lease-free reader (`composition/stores/secrets.rs` `StoredModelKeys`; org-scope subject `model-key:<sha256 hex>` of the organization, team and provider, each after its own length). The turn-token signer is still `infrastructure/signer.rs` (`<namespace>/turn-signer/`, Ed25519, private key 0600) until a leader mints turn tokens: that change signs with `DeploymentSigner` (`sign(SigningDomain, message)`) and the egress checks with `SignerPublic::read`.

### 2.2 Model accounts (P2-5 thread 5a; `nessa-conversation::application::model_accounts`)

```rust
pub struct ModelAccount { pub group: GroupId, pub keys: BTreeSet<EgressProvider> }
pub struct ModelAccounts { pub revision: Revision, pub accounts: BTreeMap<GroupId, ModelAccount> }
pub enum ModelAccountChange { KeySet { group: GroupId, provider: EgressProvider }, KeyCleared { group: GroupId, provider: EgressProvider } }
pub trait ModelAccountStore: Send + Sync {                   // adapter over RegistryStore scope "model-accounts/<org>"
    fn read(&self, org: &OrganizationId) -> ConversationFuture<'_, ModelAccounts>;
    fn apply(&self, epoch: Epoch, org: &OrganizationId, expected: Revision, change: ModelAccountChange) -> ConversationFuture<'_, Applied>;
}
pub fn payer(accounts: &ModelAccounts, owning: &GroupId, root: &GroupId, provider: EgressProvider) -> Result<Payer, PayerMissing>;
```

The leader writes key material to `SecretStore` org scope, subject `model-key:<group>:<provider>`, on `modelAccount.setKey`, after one probe of the provider. The registry doc holds only which providers have a key.

Contract suite:
- The payer never depends on the initiator (a property test over all initiators).
- The fallback is chosen only when the team has no key for that provider.
- There is no walk through intermediate groups: the payer is the team or the root only.

As built (P2-5a PR 2b):
- `ModelAccountStore` is a third document kind, `model_accounts`, in the leader's fenced `team_profiles` SQL store (`infrastructure/agent_profiles`), because a local deployment has no `RegistryStore`; the store's fence replaces the `epoch` argument. It has `read`, `replayed` and `apply(org, expected, request, change, fingerprint)`, and answers `Committed`, `Repeated`, `Stale` or `Reused`. Every committed change moves the revision, clearing an absent key too. A kept request is per caller (`principal \u{1f} requestId`) and its command includes a SHA-256 over the organization, group, provider name and key, so the same id with another key is refused `invalid_request`. The `documents.kind` CHECK gains `model_accounts` in place (no release carried the `team_profiles` store, and CODING_STANDARDS forbids a schema version bump), so a store made before this change is reset, not upgraded. A group that holds a key is not deleted (`GroupResources::keeps` answers `OwnsResources`).
- A key change (`crates/nessa-gateway/src/product/model_accounts.rs`) runs: replay check, group check, one probe of the provider (outside the lock), then under the leader's key lock (one lock for every key change): replay check, the group check again under the registry's admission hold (a set), revision check, key write or delete, then the flag and request commit; if that commit does not commit (on a store error, only once a second read shows the request unrecorded), the key found before the write is put back (the model's `Fail` step). `clearKey` takes any group id, so a key a crash left for a since deleted group can be removed (ModelAccountKeys model, `docs/state/services/gateway/model-account-keys.md`). The probe is `GET /v1/models?limit=1` (Anthropic, `anthropic-version: 2023-06-01`) or `GET /models` under the OpenAI base; 2xx accepts; 401 refuses `model_key_rejected`, and so does 403 from Anthropic, while 403 from OpenAI accepts (a restricted OpenAI key may not list models but still serves Responses); anything else refuses `model_provider_unanswered` (added to `ModelAccountErrorCode`). A crash between the key write and the commit leaves the key unrecorded until the admin's retry or the next change (the model's `leftover`).
- The key is written to the deployment's secrets store (`ModelKeyWriter` on `DeploymentSecrets`, which answers the key it replaced), on local and shared deployments alike; the probe uses the same upstream bases as the egress (`NESSA_EGRESS_ANTHROPIC_URL`, `NESSA_EGRESS_OPENAI_URL`). A key service that does not answer is `model_account_store_unavailable` and nothing is saved. Key changes are not yet written to an audit record: they go to `AuditSink` when P2-3 stage 3 ships it.
- `modelAccount.get` reads `fallsBackToOrganization` as: a team (not the root) with no key for a provider the root holds a key for.

### 2.3 Agent profiles (P2-5 thread 5b; `nessa-conversation::application::agent_profiles`)

```rust
pub const MAX_PROFILES: usize = 256;                         // profile.list is whole up to this (x-whole, §15)
pub use crate::domain::ProfileId;                           // pf_[a-z2-7]{10}; defined in domain/profile_id.rs (5.0)
pub struct AgentProfile { pub id: ProfileId, pub owner: GroupId, pub name: ProfileName, pub agent: AgentId,
                          pub model: ModelId, pub approval_mode: ApprovalMode, pub connectors: BTreeSet<ConnectorId> }
pub struct ProfileSet { pub revision: Revision, pub profiles: BTreeMap<ProfileId, AgentProfile> }
pub enum ProfileChange { Save(AgentProfile), Remove(ProfileId), Attach(ProfileId, ConnectorId), Detach(ProfileId, ConnectorId) }
pub trait AgentProfiles: Send + Sync {                       // adapter: infrastructure/agent_profiles (the team_profiles store below)
    async fn read(&self, org: &OrganizationId) -> Result<ProfileSet, TeamStoreError>;
    async fn bound_counts(&self, org: &OrganizationId) -> Result<BTreeMap<ProfileId, u64>, TeamStoreError>;
    async fn apply(&self, org: &OrganizationId, expected: Revision, request: &str, change: ProfileChange) -> Result<ProfileApplied, TeamStoreError>;
}
pub trait ProfileBindings: Send + Sync {                     // same store, table bindings
    async fn bind(&self, org: &OrganizationId, conversation: &ConversationId, profile: &ProfileId) -> Result<BindingApplied, TeamStoreError>;
    async fn unbind(&self, conversation: &ConversationId) -> Result<(), TeamStoreError>;
    async fn bound(&self, conversation: &ConversationId) -> Result<Option<ProfileId>, TeamStoreError>;
}
```

**As built (5b).** Profiles, team connectors and bindings live in one fenced `nessa-sql` store, `team_profiles` (`team-profiles.sqlite3` locally, its Postgres schema when shared), opened by the leader with every other fenced SQL store (`composition/leader.rs` `SQL_STORES`). The epoch is the store's own fence, so no method takes one. One store, not a registry document plus a column on P2-3's conversation row: a removal's in-use check (`profile_in_use`, `connector_in_use`) and an attach's connector check read in the transaction that writes, so a bind cannot land between them. Every change carries its request id, and a retry of one request is answered with its first result (`Repeated`); a new profile or connector id is derived from the organization and the request id. The store also answers the group registry's "does this group still own work" (`OwnerWorkStores.profiles`), so a team that owns a profile or connector is not deleted (`group_owns_resources`).

Rules. Each one that decides who may act is a Cedar decision (§14).
- `profile_in_use`: a profile cannot be removed while a conversation is bound to it.
- `profile_agent_unsupported`: the agent must be Claude or Codex. OpenCode and any other agent are refused.
- `profile_capacity`: refused when `MAX_PROFILES` is reached.
- `conversation.setProfile` binds only a group-owned conversation, and only to a profile that its owner may use.
- `owner.transfer` of a bound conversation to another group needs a usable `profileId`.
- Turn start re-checks the binding. Turn start is the authority (TeamProfile).

### 2.4 Team connectors (P2-5 thread 5b; `nessa-mcp-authorization`, plus composition)

```rust
// crates/nessa-mcp-authorization/src/application/team_connectors.rs
pub const MAX_TEAM_CONNECTORS: usize = 256;                  // connector.list is whole up to this (x-whole, §15)
pub struct ConnectorId(String);                              // cn_[a-z2-7]{10}
pub enum ConnectorKind { RemoteMcp { url: Url }, GithubApp { app: u64, installation: u64, host: HostName } }
pub struct TeamConnector { pub id: ConnectorId, pub owner: GroupId, pub kind: ConnectorKind, pub name: String }
pub struct ConnectorSet { pub revision: Revision, pub connectors: BTreeMap<ConnectorId, TeamConnector> }
pub enum ConnectorChange { Create(TeamConnector), Remove(ConnectorId) }
pub trait TeamConnectors: Send + Sync {                      // the team_profiles store of §2.3 (non-secret)
    async fn read(&self, org: &OrganizationId) -> Result<ConnectorSet, TeamStoreError>;
    async fn apply(&self, org: &OrganizationId, expected: Revision, request: &str, change: ConnectorChange) -> Result<ConnectorApplied, TeamStoreError>;
}
// The credential row: SecretStore org scope, subject "connector:<id>", body = ServerAuth (non-secret) + TokenMaterial + claim.
pub struct RefreshClaim { pub epoch: Epoch, pub generation: u64 }
#[async_trait]
pub trait ConnectorCredentials: Send + Sync {                // replaces AuthorizationRecords for team connectors
    async fn load(&self, id: &ConnectorId) -> Result<Option<(SecretRevision, ConnectorRow)>, RecordFailure>;
    async fn apply(&self, epoch: Epoch, id: &ConnectorId, expected: SecretRevision, row: ConnectorRow) -> Result<SecretApplied, RecordFailure>;
}
pub enum SecretApplied { Applied(SecretRevision), Stale(SecretRevision), Deposed }

// consent: crates/nessa-mcp-authorization/src/infrastructure/central_callback.rs (P2-5)
pub struct AttemptNonce([u8; 16]);                           // 128 random bits; one per consent attempt
pub struct ConsentState { pub deployment: DeploymentId, pub nonce: AttemptNonce }   // text "<deployment>.<base32 nonce>"
pub struct CallbackQuery { pub state: ConsentState, pub code: Option<String>, pub error: Option<String> }
pub enum CallbackRefusal { UnknownDeployment, NoSuchAttempt, Superseded, Expired, LeaderUnreachable }
#[async_trait]
pub trait ConsentCallbackHost: Send + Sync {                 // replaces LoopbackCallback in hosted composition
    fn redirect_uri(&self) -> Url;                            // https://callback.<cell domain>/oauth/callback, one per cell
    async fn deliver(&self, query: CallbackQuery) -> Result<Url, CallbackRefusal>;   // routes to that deployment's leader over LeaderRoute; answers the confirm page URL on A
}

// crates/nessa-github-access/src/team_app.rs (P2-5, as built)
pub trait GithubInstallationTokens: Send + Sync {            // JWT from the org's App key (secrets row org scope "github-app") -> installation token; cached until 5 min before expiry; single flight per installation
    fn token(&self, installation: u64) -> BoxFuture<'_, Result<AccessToken, InstallationFailure>>;
    fn installation(&self, installation: u64) -> BoxFuture<'_, Result<InstallationFacts, InstallationFailure>>; // refuses an installation of another App
}
```

**As built (5b, GitHub App half).** The org registers its own App with GitHub's manifest flow: `githubApp.register` (Cedar `connector.manage` on the root's `github-app` resource) answers a one-time start link on the gateway's origin; the start page binds the attempt to the browser by cookie and posts the manifest to GitHub; the callback converts the code; a confirm page names the App's slug and owner before it is stored. The registration and its key are one secrets row (`github-app`), written at the absent revision, so a second registration answers `AlreadyRegistered`. `githubApp.read` answers the App and its install link. `connector.create` with `github_app` checks the installation belongs to that App. `gitCredential.mint` asks `connector.use` (method `git/credential`) before and after the mint and requires the same installation both times. Sandbox egress allows the git hosts of the profile's GitHub App connectors. Models: `GithubInstallationTokens.tla`, `GithubAppRegistration.tla`.

**Refresh.** `AuthorizationOwner` keeps its domain machine (`domain/machine.rs`) and single flight. Its refresh changes as follows:
- `Claim` is `apply(epoch, expected r, row with claim)`. On `Stale` or `Deposed`, it does not POST.
- `Publish` is an `apply` that requires the leader's own claim.
- A claim from a lower epoch found on load leads to `NeedsConsent`. The old refresh token is never re-sent.

**Consent (ConnectorRefresh model, R2-M5):**
1. `connector.authorize` opens an attempt on the leader. The attempt is held in memory only: nonce, PKCE verifier, connector, the browser session that called it, and a deadline. It answers the consent URL with `state = <deployment>.<nonce>`. Starting a new attempt supersedes the older one. Every authorize URL asks for `prompt=consent` where the provider supports it. GitHub OAuth Apps cannot force a prompt: a person who authorized the client once is redirected with a code at once. So a code for such a provider counts as obtainable by a lure, and step 2's one delivery is what stops the lure, not the prompt.
2. The provider redirects the browser to the cell's callback host. `deliver` parses the deployment, finds its leader over `LeaderRoute`, and hands over `(code, state)`. The leader accepts only the latest attempt with that nonce. **One delivery per attempt (`OneDelivery`):** the first callback carrying the nonce ends the attempt for every later callback, whatever its session, code or outcome; a replay finds `NoSuchAttempt`. The leader exchanges the code with that attempt's verifier and holds the result as **pending**, together with the account identity the provider returned. Nothing is stored.
3. The browser is redirected to the confirm page on the deployment's own origin A, with the nonce. The page requires the cookie session that started the attempt (`SessionBound`). The first arrival carrying the nonce settles the attempt: from the starting session, the page shows the provider account and the admin confirms it, and only then does the leader `apply` the token row (`ConsentByOwnAdmin`, the `Confirm` step); from any other session, or none, it is refused and the pending result is discarded. A later arrival with that nonce finds `NoSuchAttempt`. The model's `Callback` is the callback together with this first arrival.
4. An admin confirms only an account that the admin controls. So a code injected into the admin's own browser waits for a confirmation that never comes.
5. **Consent lure (R3-M1).** One callback host serves every deployment of the cell, so the OAuth client is shared. An adversary admin of B makes the admin of A load B's consent URL. A provider with no forced prompt issues a code for A's admin's account on B's attempt, and A's admin's browser delivers it and arrives at B's confirm page without B's session. That ends B's attempt, so the code, leaked afterwards, finds `NoSuchAttempt` when the adversary presents it in B's own session. Without one delivery the adversary would pass the session check and PKCE and confirm the account (the `Lure` action; the probe "Keep the attempt open after a callback from another session" breaks `ConsentByOwnAdmin`).

**The state is not signed (R2-M5).** A signature would guard nothing. A state naming another deployment finds no attempt with that nonce there, and the nonce is 128 random bits held only by the leader. The probes break `ConsentByOwnAdmin` in four ways: without PKCE, without the session binding, without the confirm step, and without one delivery per attempt.

**Relay admission** (`composition/mcp_servers.rs`, relay in `nessa-gateway/src/mcp_servers/`):
- For a group-owned conversation, the stand-in list at open is the bound profile's attached connectors, never the gateway-wide personal set.
- Each call asks Cedar `connector.use`, with the profile as read now.
- The team resolver takes a `ConnectorId` only and reads only `SecretScope::Org` subjects (a type-level rule). So person-scope sign-ins (`SecretScope::Person`, the GitHub vault, personal MCP servers) are not reachable from that path.

Contract suites:
- `ConnectorCredentials`: CAS stale; fence deposed; a claim survives a restart; a publish without the leader's own claim is refused.
- `ConsentCallbackHost`: an unknown or expired nonce is refused; a state for deployment B is never delivered to A; a delivered callback reaches only the leader; a confirm from another browser session is refused; nothing is stored before the confirm; a second callback with a delivered nonce finds `NoSuchAttempt`; **a callback refused for its session ends the attempt**, so the same nonce later presented from the starting session, with any code, finds `NoSuchAttempt`; every authorize URL of a provider that supports it carries `prompt=consent`.
- `GithubInstallationTokens`: one mint for N concurrent callers; expiry is respected.

**As built (5b, consent half).** `ConnectorCredentials::load` answers `(SecretRevision, Option<ConnectorRow>)`, so a deleted row keeps its revision, and `apply(org, id, expected, Option<row>)` takes its epoch from the store. Until P2-3's `SecretStore`, the row is in its own fenced SQL store, `connector_credentials`, sealed with a key that is itself a row of the deployment secrets store (org scope `connector-credentials-key`, made once, `DeploymentSecrets::connector_row_key`), so every leader opens the same rows; shared deployments do not compose the consent site yet. `connector.authorize` answers, as `consentUrl`, a one-time start link on the gateway's own origin; the browser that opens it first is the attempt's session (the desktop app has no browser cookie to bind instead). `ConsentCallbackHost` is `RoutedCallbackHost` over `ConsentLeaders`; locally one deployment, `local`, served on the gateway's own origin (`/oauth/start/{token}`, `/oauth/callback`, `/oauth/confirm`). The account shown at the confirm page is the provider's `id_token` claim, or a warning that none was named. `CallbackQuery` is named `ConsentCallbackQuery`, beside the personal owner's `CallbackQuery`. `GithubInstallationTokens` comes with the next PR.

**As built (5b, relay half).** A team chat's MCP stand-ins are chosen per provider open: `McpServerSource::servers_for(session)` asks `ConversationService::team_session`, which answers `Personal` for a person's chat (the configured servers, as before) or the stand-ins for its profile's remote connectors now (an unbound or unusable profile gets none), beside the built-in servers whose `person_credentials()` is false. The relay holds the same `TeamRelay` (a `TeamSlot` filled once the conversation service and the team owner are composed, before the relay listens; unfilled, every hello is refused `unavailable`) and admits a team chat's hello only against that list, keyed `team_digest(org, connector, url)`. The remote is opened with `McpServers::open_remote_authorized`, whose authorization is `TeamConnectorOwner::bearer(org, connector)` for that session alone; a 401 passes the last generation back as `rejected`, so a refresh runs through real turns. Every request that reaches what the server holds asks the owner's `CallGate`, here `ConversationService::connector_use`: the turn running now (its initiator as the `AgentTurn` principal), the profile read now, the chat's owner as context `chat`, and Cedar `connector.use`; a refusal answers JSON-RPC -32001 (`connector_use_denied`) and is not sent. Each decision goes to `ConnectorUseAudit` (locally `DurableConnectorUseAudit`, one synced record a decision under `audit/connector-use`) before it is answered, and a decision that cannot be recorded is refused (`connector_use_unavailable`). A GitHub App connector is not offered as a stand-in; its tokens are minted by `gitCredential.mint`.

### 2.5 `SandboxProvider` (P2-6; `nessa-sandbox::application::provider`)

The provider handles lifecycle only. It is idempotent by `InstanceKey`. A stop or start answers when asked, and only `state` settles it. It holds credential references and egress rules, never key values. The agent stream never passes through it.

```rust
#[async_trait]
pub trait SandboxProvider: Send + Sync + 'static {
    fn capabilities(&self) -> ProviderCapabilities;
    async fn create(&self, key: &InstanceKey, spec: &SandboxSpec) -> Result<Created, SandboxError>;
    async fn restore(&self, key: &InstanceKey, spec: &SandboxSpec, from: &SnapshotRef) -> Result<Created, SandboxError>;
    async fn start(&self, key: &InstanceKey) -> Result<Asked, SandboxError>;
    async fn stop(&self, key: &InstanceKey) -> Result<Asked, SandboxError>;
    async fn state(&self, key: &InstanceKey) -> Result<InstanceState, SandboxError>;
    async fn snapshot(&self, key: &InstanceKey, request: SnapshotRequest) -> Result<SnapshotRef, SandboxError>;
    async fn delete_snapshot(&self, snapshot: &SnapshotRef) -> Result<Asked, SandboxError>;
    async fn destroy(&self, key: &InstanceKey) -> Result<Destroyed, SandboxError>;
    async fn list(&self, sandbox: &SandboxId) -> Result<Vec<Listed>, SandboxError>;
    async fn list_deployment(&self, deployment: &DeploymentId) -> Result<Vec<Listed>, SandboxError>;   // by label; used by the restore and the sweep
}
pub struct ProviderCapabilities { pub kind: ProviderKind, pub snapshots: SnapshotMode, pub egress: EgressEnforcement, pub idempotency: Idempotency }
pub enum ProviderKind { Memory, LocalProcess, Cloudflare, FlyMachines }   // Memory: the in-process fake, never composed for hosted
pub enum SnapshotMode { Native { max_bytes: u64 }, RunnerArchive { max_bytes: u64 }, RunnerUpload { max_bytes: u64 } }   // RunnerUpload: only a connected runner can make one (EC2), so a lost runner's generation is given up
pub enum EgressEnforcement { Outside, InsideOnly, None }    // hosted composition refuses None
pub enum Idempotency { Native, Tagged }
pub struct Created { pub instance: ProviderInstanceId, pub state: InstanceState }
pub enum Asked { Asked }
pub enum InstanceState { Absent, Starting, Running, Stopping, Stopped, Gone }
pub enum Destroyed { Confirmed, NotFound, Uncertain } // NotFound: the cloud lists no live one, which may be too early to say Gone
pub struct Listed { pub key: InstanceKey, pub instance: ProviderInstanceId, pub state: InstanceState }
pub struct SnapshotRequest { pub upload: Option<PresignedUpload> }   // RunnerArchive providers: where the runner uploads
pub enum SandboxError {
    Unavailable(String),          // nothing happened that a retry with the same key cannot finish
    Uncertain(String),            // may have taken effect: settle with state()
    Refused(SandboxRefusal),
    NotFound,
    SnapshotTooLarge { max_bytes: u64 },
    InvalidSpec(String),
}
pub enum SandboxRefusal { Quota, ImageNotAdmitted, SizeNotOffered, KeyRetired, EgressUnenforceable }
```

The contract suite is `pub async fn provider_contract(p: &dyn SandboxProvider, image: &ImageRef, harness: &dyn ProviderHarness)`, behind the `nessa-sandbox` feature `contract-tests`. It runs on local-process and the memory fake in CI, on local-process with the real runner in the `Sandbox runner` workflow (`NESSA_SANDBOX_RUNNER` names the runner; the test leader there is a socket that records each runner's `hello`; it does not run as root, because a runner started as root puts its firewall on the machine it runs on), and on Fly live (`NESSA_SANDBOX_LIVE=fly`) in a nightly job. `ProviderHarness` is what the suite needs from inside an instance and cannot ask the port: the secret the spec names and its value, the snapshot limit, writing a workspace file, the workspace digest (case 6), the runner's pid-1 environment (case 9), the adapter's log (case 9), a fault hook that loses the next answer (case 12), the egress probes as an `EgressReport` (case 8; required when `capabilities().egress` is not `None`) and the runner's `hello` within the wake budget (case 13; `None` from a harness with no runner, as the memory fake has).
1. `create` twice with one key gives the same `ProviderInstanceId`, and `list` shows one.
2. `create` with a destroyed key, including any key of an older store incarnation that was destroyed, gives `Refused(KeyRetired)`.
3. `stop` answers `Asked` before it takes effect. `state` reaches Stopped or Gone within 180 s. `stop` of Absent is `Asked`, and stopping twice is `Asked`.
4. `stop(g)` never changes the state of `g+1` of the same sandbox.
5. A `start` after a `stop` of the same key may bring it up (late asks do). `list` shows it, so the controller can sweep it.
6. `restore(g+1, snapshot of g)` gives a workspace tree digest and a runner native store equal to the snapshotted ones. The digest covers paths, modes, contents, and untracked and dirty git state.
7. `snapshot` above `max_bytes` gives `SnapshotTooLarge`, and nothing is returned. The limit counts archive bytes, so the suite fills the workspace with bytes that do not compress.
8. Egress, for `Outside` and `InsideOnly`:
   - Turn and task uids connect only to `127.0.0.1:7480` and `127.0.0.1:7481`.
   - The CONNECT proxy refuses a host outside the last `egressPolicy` with 403 and reports it.
   - From a task uid, `curl https://<allowed host>/` with no proxy flags succeeds, through the runner-set `HTTPS_PROXY` (R2-M9).
   - `git fetch` from a task uid uses the proxy and the credential helper.
   - The runner uid reaches only `Allow` hosts.
   - An mTLS client certificate from inside the instance reaches an echo server through the provider's outbound path unchanged (M14).
9. `EnvValue::Secret` is delivered to the runner (pid 1 env, root-only). It never appears in the `Debug` output of the spec or the answers, in `list`, in `state`, or in adapter logs.
10. `destroy` gives Confirmed, or Uncertain followed by `state` Gone. For an instance the cloud does not list, or lists as gone, it gives NotFound. `delete_snapshot` followed by `restore` from it gives `NotFound`.
11. `list(sandbox A)` never shows B's instances. `list_deployment(D)` shows every instance labelled `D` and no other deployment's.
12. A fault hook (fake and local) makes the side effect happen and loses the answer. The call gives `Uncertain`, and `state` tells the truth.
13. Boot: a `create` with the runner image reaches a `hello` at a test leader within the wake budget.

Adapters:
- **`LocalProcessProvider`** (`infrastructure/local_process.rs`).
  - Instance: the directory `<root>/<name>/` plus a `nessa-sandbox-runner` child process. Snapshot: a runner archive to a local-file `BlobStore`.
  - Egress is `None`, except when run as root in a network namespace (`unshare -n` plus a veth to the egress). The CI job `sandbox-root` runs that way, and case 8 runs there.
  - Idempotency is `Native`. It exposes its process table to the `local-sandbox-host.mjs` fixture.
- **`FlyMachinesProvider`** (`infrastructure/fly.rs`, `reqwest` to the Machines REST API). This is the first hosted provider.
  - One app per cell and one Machine per `InstanceKey`. Idempotency is `Tagged`, through machine metadata `nessa_key`.
  - Stop is `POST /machines/{id}/stop`, and state comes from `GET /machines/{id}`.
  - Snapshots are `RunnerArchive` to `BlobStore`. Egress is `InsideOnly`, through runner nftables.
- **`CloudflareSandboxProvider`** (`infrastructure/cloudflare.rs`, with the Worker shim `deploy/cloudflare/sandbox-shim/`). It stays a measured comparison. It becomes a hosted provider only after case 8's mTLS passthrough passes on its outbound path (M14).

### 2.6 `SandboxStore` (P2-6; `nessa-sandbox::application::store`)

There is one fence per store per org. It is raised on acquire, before any read. `apply` is one call: a compare-and-set on the record's revision, refused `Deposed` below the fence.

```rust
pub trait SandboxStore: Send + Sync + 'static {
    fn raise(&self, epoch: Epoch) -> Result<Fenced, SandboxStoreError>;
    fn load(&self, sandbox: &SandboxId) -> Result<Option<Stored>, SandboxStoreError>;
    fn list(&self) -> Result<Vec<Stored>, SandboxStoreError>;
    fn apply(&self, epoch: Epoch, sandbox: &SandboxId, expected: Option<Revision>, record: &SandboxRecord)
        -> Result<Applied, SandboxStoreError>;                    // nessa_deployment::application::{Applied, Revision}
    fn remove(&self, epoch: Epoch, sandbox: &SandboxId, expected: Revision) -> Result<Applied, SandboxStoreError>;
}
pub struct Stored { pub revision: Revision, pub record: SandboxRecord }
pub struct SandboxRecord {
    pub sandbox: SandboxId, pub conversation: String,
    pub store: StoreIncarnation,                                  // the incarnation its instance keys carry
    pub generation: Generation, pub state: SandboxState, pub snapshot: Option<SnapshotRef>,
    pub provider: ProviderKind, pub spec_digest: [u8; 32], pub last_active_ms: u64,
}
pub enum SandboxState {
    Asleep,
    Waking { asked_at_ms: u64, attempt: u32 },
    Awake { instance: InstanceNonce, since_ms: u64 },
    Stopping { asked_at_ms: u64 },
    Destroying,
}
pub enum SandboxStoreError { Unavailable(String), Corrupt(String) }
```

A record whose `store` differs from the leader's incarnation was copied in by a restore. The controller's `roll_forward` treats it as `Asleep`, with its snapshot, and the next wake uses a key with the new incarnation.

The contract suite is `sandbox_store_contract(first: &dyn SandboxStore, second: &dyn SandboxStore)`, two handles on one database:
- CAS conflict, on `apply` and on `remove`.
- `Deposed` below a raised fence, for both `apply` and `remove`.
- Raising is monotone: a lower raise leaves the fence where it is and answers `Fenced::Deposed`; the controller's acquire then fails `NotLeading` instead of serving records it cannot write.
- Two stores on one database with a deposed writer.
- A revision is never reused, even after a `remove` and a new record under the same id, so a writer holding the old revision conflicts.
- `apply` answers `Corrupt` for a record whose `sandbox` is not the id it is written under, or whose `conversation` is not that sandbox's conversation.

Adapters:
- memory: `nessa-sandbox/src/infrastructure/memory_store.rs`;
- SQLite and Postgres: one adapter, `SqlSandboxStore` in `nessa-sandbox/src/infrastructure/sql_store.rs`, over the fenced `nessa_sql::SqlStore` (P2-3). Its schema `nessa_sandbox::infrastructure::SQL_SCHEMA` (store name `sandboxes`, v1) has tables `sandbox_revision(singleton, last)` and `sandbox_records(sandbox pk, revision, body)`; the body is the record as JSON. The fence is the SQL store's own. The leader opens it with its other SQL stores while it acquires (`SANDBOXES` in `composition/leader.rs` `SQL_STORES`), so the fence is raised before any read. There is no `nessa-postgres/src/sandboxes.rs`.

#### 2.6.1 Controller, admission and runner hub (P2-6c, as built)

The lifecycle is modelled in `docs/state/tla/services/gateway/SandboxController.tla` (pages `gateway-sandbox-controller`, `gateway-sandbox-controller-restore`, `gateway-sandbox-controller-lost` and `gateway-sandbox-controller-forfeit`, probes in `scripts/state-docs/probes/sandbox-controller.mjs`). The pure decisions are `nessa_sandbox::domain::lifecycle`; `SandboxController` only reads, decides, writes and then calls the provider.
- **Wake** signs and writes the bootstrap secret for the planned key, then writes `Waking` at the next generation (if that write loses, it forgets the secret only when the record does not name the key, since a racing wake of the same key owns it), then asks `create` (or `restore` from the record's snapshot). The runner's environment is only `NESSA_RUNNER_URL` (literal) and `NESSA_BOOTSTRAP_TOKEN` (`EnvValue::Secret`, subject `sandbox-bootstrap:<instance name>`). The leader puts nothing else in `spec.environment`; the provider adds its own reserved variables (6b: `NESSA_RUNNER_EGRESS`, and `NESSA_RESTORE_URL`/`NESSA_RESTORE_SHA256` on a restore).
- **Admit** verifies the `nsb1`/`nss1` credential, accepts a `hello` only for the record's own key (`ForeignIncarnation`, `ForeignGeneration`, `Superseded`, `Destroyed` otherwise), writes the record on every accepted hello (`Awake` from `Waking`, otherwise only `last_active_ms`, so a snapshot asked before a re-dial cannot commit: `HelloTouches`), deletes the bootstrap secret, and answers `adopt` with a session token, the workload certificate and `egressPolicy`.
- **Sleep** asks the runner to snapshot, asks the provider, and commits `Stopping` with the snapshot only at the revision it read (`SnapshotAtRevision`): an answer that arrives after a reset or any other write is dropped and its snapshot deleted.
- **Reset** writes `Asleep` with no snapshot, keeping the generation (the next wake moves to a new one); **destroy** keeps a `Destroying` tombstone, written even when the sandbox has no record yet, so no key of that sandbox is ever asked again (`TombstoneOnDestroy`). A record of another store incarnation is rolled forward to `Asleep` under the leader's incarnation before any decision (`RollForwardStore`).
- **Sweep** settles `Stopping`, times out a lost wake, and for an `Awake` record whose runner has been absent past the budget and whose `last_active_ms` is older than it, asks the provider for a snapshot of the disk (running or stopped: a stopped instance keeps its disk) and commits `Stopping` with it at the revision it read, then stops the instance; it settles such a record without a snapshot only when the provider reports the instance gone (an absent answer waits for the next sweep), and destroys provider instances no record serves. A failure local to one sandbox (an oversized snapshot, a provider or store error) goes in `Swept.failed` and the sweep goes on; only `NotLeading` stops it. It lists the provider first and reads each listed sandbox's record afresh before destroying, so an instance created after the record was written is never taken for an orphan.
- The hub registers an adopted runner, then checks again that the record still names it (`serving`), and does the same after each renewal: a reset or destroy that lands while a certificate is being issued is caught by either its close or that check.
- **Audit.** Every committed record write goes to the `SandboxAudit` port as one `SandboxAuditEvent {sandbox, action, initiator, epoch, before, after, revision, instance, effect: None}`. Every provider cleanup it then asks for (destroying an instance, including the sweep's orphans, and deleting a snapshot) is its own event with `effect: Some({kind, outcome})`, where the outcome keeps what the provider said apart: `Asked` (accepted, not confirmed), `Confirmed`, `NotFound` (the cloud lists no such instance), `Uncertain` or `Failed`; `Swept.destroyed` lists only confirmed destroys. `wake`, `sleep`, `reset` and `destroy` take the caller's `Initiator::Person`; a hello is `Initiator::Runner(key)`; acquire and the sweep are `Initiator::Leader` (no person is invented for a timeout or a lost runner). An audit that fails does not stop the operation's cleanup (the instance is still destroyed, the snapshot still deleted); the operation then answers `ControllerError::Audit`, carrying any other error it also met. `MemorySandboxAudit` serves tests; the durable adapter is P2-3's `AuditSink` (row 8 of the handoff table).

Ports of the sandbox crate and who fills them:
- `SandboxSecrets` (read, write, delete by scope and subject) is filled by `DeploymentSecrets` over P2-3's `SecretStore` (§18); the root CA is cell scope `sandbox-root-ca`, stored as JSON `{certPem, keyPem}`, made once by `ensure_root`. `MemorySandboxSecrets` serves tests.
- `RunnerTokenSigner` (Ed25519 sign and verify) is filled by the deployment signer under the domain `nessa-sandbox-runner-token/v1`; `MemoryRunnerTokenSigner` serves tests.
- `TurnTokenMinter` (`NoModelAccounts`, refuses `model_account_missing`) until 5a; `GitCredentialSource` (`NoGithubInstallations`, refuses `github_unavailable`) until 5b. The hub checks incarnation, epoch, conversation and (for git) the allow set's git hosts before either is asked.

`RunnerHub` (`nessa-gateway::sandbox_runner`) serves `GET /v1/sandbox-runner` (`router(hub)`): an `Origin` other than a trusted one is refused 403 before the upgrade, frames are capped at `MAX_FRAME_BYTES`, the first frame must be `hello` within the handshake time, one connection per sandbox (a newer one replaces the older), keepalives both ways, silence past `SILENCE_LIMIT` closes, and the session is renewed with a fresh `adopt` every `SESSION_RENEWAL`. It is the controller's `RunnerLink`. It refuses to send `launch` or `runBound` while the controller holds the sandbox's runs (`RunnerLink::hold_runs`, on whichever connection is current, a reconnect included, held by one sleep at a time, taken before it asks for the snapshot and released only when the stop commits and closes the connection or the sleep gives up: `RunsWaitForSnapshot`), checks `serving` again before any mint, and holds each connection's allow set with its revision as the one copy the git check reads. `egressPolicy.revision` counts per connection from the `adopt` that opened it; a revision is taken before the set is derived, an older derivation never replaces a newer one, and a derivation started on a connection is published only to that connection (a replacement starts its own count). A refresh whose derivation fails (connectors, Cedar or the audit unavailable) publishes an empty set at its revision and answers `NotSent::PolicyUnavailable`, so a failure never leaves an older, wider set in force. A refresh counts as a newer derivation even when no connection is registered. An adoption whose allow set was derived before a newer derivation for the same sandbox is adopted with nothing allowed and refreshed at once, so a reconnect never brings back a host a refresh removed. A snapshot ask that its caller drops is removed from the connection with it, so a cancelled sleep never leaves runs refused. Everything else the hub holds belongs to one connection. The run hold is the exception, because what it protects (no run starts until the sleep's stop commits) is about the sandbox: a `RunHold` is a numbered hold on the sandbox, only that number releases it, and `snapshot` takes the hold and is refused once its number is no longer the sandbox's hold. The connection loop never awaits a mint, a certificate or a lookup itself: each mint request and each renewal runs as a task of the connection (dropped with it), while every other frame (run events, snapshot answers) is handed on in the loop itself, in the order it arrived, before the next frame is read, so keepalives, silence and close keep working while one stalls. At most `HubTiming.in_flight` (32) such tasks run per connection; while they are all busy the hub reads no further frames, so a runner that keeps asking is held back and, if nothing finishes within the silence limit, closed. Closing a connection (sleep, reset, destroy, a replacement) marks it closing at once: `send` refuses it from then on, and frames already queued for it are dropped, never sent behind the close. The silence limit is checked before every step of the loop, which picks fairly among its sources, so a backlog of outgoing frames never keeps a runner that stopped sending registered. Every await on the connection itself is bounded too: each socket write (frames, keepalives, the close) gives up after `HubTiming.write` (the silence limit) and ends the connection, and admitting a `hello` gives up after the silence limit, so a runner that stops reading is unregistered and shows as absent. Composition mounts the route on the leader's router when a provider is configured (6d).

### 2.7 `WorkloadIssuer` (P2-6; `nessa-sandbox::application::workload`)

```rust
pub struct WorkloadCertificate { pub chain_pem: String, pub key_pem: Zeroizing<String>, pub not_after_ms: u64 }
#[async_trait]
pub trait WorkloadIssuer: Send + Sync + 'static {
    async fn issue(&self, key: &InstanceKey, deployment: &DeploymentId, ttl: Duration) -> Result<WorkloadCertificate, IssueError>;
}
```

It signs with the sandbox root CA key (§11), read through `SecretStore` cell scope `sandbox-root-ca` (the `SandboxSecrets` port until P2-3's lands, §2.6.1). The certificate is delivered only in `adopt`, with a 24 h TTL, and re-issued in every `adopt`; the runner has none before it is admitted.

The contract suite is `workload_contract(issuer: &dyn WorkloadIssuer, root_pem: &str)`; the memory adapter (`MemoryWorkloadIssuer`, its own in-memory root) runs it in P2-6.0, and 6c's `SecretStore`-backed issuer runs it too. A TTL above 24 h is `IssueError::TtlTooLong`. The relay and egress cases need the relay and the egress, so they run in 6c (and 5a for the egress).

Contract cases:
- The certificate's one DNS name equals `key.workload_name(deployment)` (the name can pass the 64-character common-name limit, so the common name is not part of the contract); its extended key usage is client authentication; `key_pem` is the key the certificate certifies; the chain ends at the sandbox root, which signs the leaf; `not_after_ms` is the certificate's own, for any TTL up to 24 h.
- The leader relay's TLS acceptor refuses it. The relay's roots never include the sandbox root, and its name check `peer_is_named` (`leader_relay/infrastructure/tls.rs:94`, called at `endpoint.rs:81`) refuses the name.
- The egress accepts it, and refuses a replica certificate.

### 2.8 `DeploymentAdministration` (P2-H; `crates/nessa-deployment/src/application/administration.rs`, adapter `crates/nessa-postgres/src/administration.rs`)

```rust
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SchemaVersion { pub schema: String, pub component: &'static str, pub found: Option<i32>, pub expected: i32 }
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RestoreSource { pub database_url: String }        // the scratch database the operator restored to point T
#[derive(Debug)]
pub enum AdminError { Held { until_lease_expiry: bool }, Deposed, NotThisDeployment, Mismatch(Vec<SchemaVersion>), Source(String), Unavailable(String) }
#[async_trait]
pub trait DeploymentAdministration: Send + Sync + 'static {
    async fn schema_report(&self) -> Result<Vec<SchemaVersion>, AdminError>;
    async fn recreate(&self, confirm: &DeploymentId) -> Result<Recreated, AdminError>; // Recreated { before: Option<LeaseTerm>, after: LeaseTerm }
    async fn restorable(&self, grant: &LeaseGrant, source: &RestoreSource) -> Result<(), AdminError>;
    async fn adopt_restore(&self, grant: &LeaseGrant, source: &RestoreSource) -> Result<LeaseTerm, AdminError>;
}
```

It uses §1.1's `StoreIncarnation` and `LeaseTerm`, and declares no type of its own for them.

As built (H-B), "the deployment's schemas" are `d_<D>`, `r_<D>` and one schema per fenced SQL store (`s<store>_<D>`, the leader's `SQL_STORES`). The Postgres adapter is given that list, as a `SchemaLayout` for each schema: its components, where its fence is, and its liveness tables. It never finds a deployment's schemas by a name pattern, because one deployment's name can end another's. `u_<D>` is in no layout.

The liveness tables of `d_<D>` (`deployment_lease`, `deployment_replicas`, `leader_route`) hold no fact of the point T. A restore does not copy them: it keeps the live lease row at `grant.epoch`, gives it a fresh `store_incarnation`, and empties `leader_route`. The replica incarnations therefore never go back.

Guarantees, each a case in the contract suite (memory and Postgres):
- **`schema_report`** lists every registered `SchemaComponent` and writes nothing.
- **`recreate`**:
  - refuses `Held` while the lease row's store-side deadline is in the future;
  - refuses `NotThisDeployment` when `confirm` is not this deployment;
  - drops every schema of the deployment and makes its registered components again in one transaction. The new lease row gets a fresh incarnation from the column default. `r_<D>` belongs to event-stream: `recreate` calls its `PostgresStore::recreate_in` in the same transaction, which leaves an empty store whose fence is already at the new epoch, so the record store is never absent;
  - never lets the epoch go back, because every fence assumes it only rises. The new lease row starts at the highest of the old lease epoch and every fence it could read, plus one, and each fence it makes again is seeded to that epoch. A process of the old deployment is therefore refused by the new stores, and its `keep_alive` is `Lost`;
  - returns the term it ended and the new one (`Recreated`), which the command writes as `deployment.recreated` in `AuditSink`. As built (H-B), `AuditSink` is a port in `nessa-deployment` (`record(&AuditEvent { kind, initiator, fields })`, where an event cannot be built without its initiator; for an operator's command that is `operator:<login>` of the machine that ran it); its hosted adapter appends to `a_<D>.audit_events` (with the database user and client address the database saw), a schema no restore copies and no recreate drops. An audit write that fails, or does not answer within 30 seconds, fails the command, which says the recreate happened and reports no success.
- **`restorable`** answers every refusal `adopt_restore` would give for this grant and source, and writes nothing. It is the same code as `adopt_restore` without the copy. The command asks it before it destroys any sandbox (§13.1 step 3), so a source that does not fit costs nothing; `adopt_restore` still checks again in its own transaction.
- **`adopt_restore`** (§13):
  - refuses `Deposed` unless `grant` is the live lease;
  - refuses `Source` when the scratch copy's schema versions, tables or columns differ from the cell's, when the scratch copy is the cell's own running database (it can see a lock the cell's transaction holds; a point-in-time copy of the same cluster cannot, and is accepted), and when a fence in it is above `grant.epoch` (it is from another line, not from this deployment's past), and `Mismatch` when the cell's own versions are not this build's;
  - in one transaction, replaces the rows of every schema of the deployment with the scratch copy's (the liveness tables excepted), sets every sequence to the scratch copy's value, writes the lease row as `(fresh incarnation, grant.epoch)` with its deadline moved one ttl ahead (a copy may take longer than one ttl), raises every fence in the copied schemas to `grant.epoch`, and clears `leader_route`;
  - returns the new `LeaseTerm`;
  - is idempotent on `grant.epoch`: a second call with the same grant returns the term the first one wrote and copies nothing, whatever source it names. One grant restores once; another restore takes another grant.

Further cases:
- A replica that still holds epoch `grant.epoch - 1` is refused by every fence afterwards.
- A per-deployment copy leaves the other deployments' schemas untouched.

### 2.9 Cells (P3-1)

```rust
#[async_trait]
pub trait TenancyStore: Send + Sync + 'static {
    async fn read(&self, deployment: &DeploymentId) -> Result<Option<OrgTenancy>, TenancyError>;
    async fn list(&self) -> Result<Vec<OrgTenancy>, TenancyError>;
    async fn put(&self, expected: Option<Revision>, next: OrgTenancy) -> Result<TenancyApplied, TenancyError>;
}
```

Guarantees:
- There is one row per deployment per cell, CAS by revision. `put` never lowers `placement_epoch`.
- `put` answers `TenancyApplied`, decided by `decide` inside the transaction that holds the row, in this order (model `TenancyRow`, page `docs/state/services/cells/tenancy-row.md`):
  1. `expected` is not the stored revision (`None` for no row): `Conflict`. The caller reads again.
  2. The stored row is `Gone`: `Refused(Terminal)`.
  3. `next.placement_epoch` is below the stored one: `Refused(StaleEpoch)`.
  4. `next.organization` is not the stored one: `Refused(Organization)`.
  5. The next revision or `next.placement_epoch` is above `MAX_COUNTER`: `Refused(Range)`.
  6. Otherwise `Committed(revision)`: 1 for a first row, else the stored revision plus 1.
- A first row may be in any state. A first row that is `Gone` is a tombstone: it refuses a late create of a deployment the control plane already retired.
- `list` returns every row ordered by deployment (byte order).
- The contract suite (memory, SQLite, Postgres) covers: CAS conflict; the epoch is never lowered; the organization never changes; a refused put changes nothing; `read` after `put` on another handle; `Gone` is terminal (re-creating means a new `DeploymentId`); `list` is consistent. A seeded replay checks each adapter's answers against `decide`.
- Adapters: Postgres `c_<cell>.org_tenancy` (`nessa-postgres/src/tenancy.rs`); a SQLite adapter for the local cell of one (`nessa-sql/src/tenancy.rs`); memory. Stored rows are read through `OrgTenancy::from_columns`, which answers `Corrupt` for a row outside these bounds.
- The table is the cell's, not a deployment's: it has no deployment fence, and no deployment role can read it.

Runtime rules (recorded decision 26: one gateway process per organization; feature `design/features/gateway/cell-process.md`):
- A deployment's runtime is a process: the same `nessa server` a single-organization hosted deployment runs, started by the cell with that deployment's settings. It is the only holder of its deployment's stores, and no process holds another deployment's handle, because each process is given one deployment's settings only.
- The cell starts a deployment's gateway at the first request for it on a Serving row and hands it to requests once `GET /health` answered 200 on the gateway's unix socket. The cell reaches a gateway only through that socket: each launch gets a new directory under `NESSA_CELL_SOCKETS` (mode 700, never used by another launch, also across cell restarts), passed as `NESSA_SOCKET_DIR`. A loopback port is not used to reach a gateway, because a port can pass to another process while a request is on its way. A gateway that exits first, or is not healthy within the start time (120 s), is killed and its requests are refused `Unavailable`.
- When the row leaves Serving the cell sends the gateway SIGTERM, and SIGKILL after the grace time (30 s). The slot is free only when the process has exited, so a resumed deployment never has two gateways. The process lifecycle is one pure function (`cell::child::step`), walked in every order of its signals: one start report, one stop signal and one kill at most, none after exit.
- The host watches `stopped` of every runtime it keeps, from the moment it keeps it, so no one outside reports an exit and an exit cannot arrive before the host knows the runtime. A gateway that exits by itself is treated as told to stop; a request that joined its start and was not yet handed it is refused `Unavailable`; the next request on a Serving row starts another. The cell does not restart a gateway that nobody asks for.
- A deployment's settings are the file `<NESSA_CELL_DEPLOYMENTS>/<deployment>.env`, `NAME=value` lines of the gateway's own settings (§12.2). The gateway's environment is the cell's own environment without every `NESSA_` variable, then the file, then `NESSA_HOST` (loopback), `NESSA_PORT` (0, any free port) and `NESSA_SOCKET_DIR` set by the cell. A file that names another `NESSA_DEPLOYMENT_ID`, `NESSA_HOST`, `NESSA_PORT`, `NESSA_SOCKET_DIR` or one of the cell's own settings (the eight in §12.2, listed once as `CELL_SETTINGS`) is refused; a gateway setting such as `NESSA_CELL_KMS_KEY_ID` belongs in the file, and so is a deployment without a file.
- The front (`cell::front`) listens on `NESSA_CELL_LISTEN` behind the TLS front. It reads one HTTP/1 request head (32 KiB and 10 s at most), takes its one Host, and maps it to the deployment whose settings file names that host as `NESSA_PUBLIC_ORIGIN` (a host two files name maps to neither; the files are read again every 2 s). It then asks the host to admit, and forwards the connection to that gateway byte for byte, the head included, so the gateway's own Host and Origin rules (§12.1) still decide. A head with no Host, two Hosts, an absolute target or another protocol is answered 400; a host no file names, or a row that is not Serving, 421 with `Nessa-Placement-Epoch` (1 for no row); a deployment that cannot be reached now, 503 with `Retry-After`. `GET /health` on a host no file names is the cell's own health.
- The cell calls `observe` every 2 s. When it is told to stop it drains: every gateway is asked to stop and waited for.
- Until the admin API server is built, an operator writes rows with `nessa cell tenancy put` and reads them with `nessa cell tenancy list`, on the same store the cell reads.

Cell host rules (model `DeploymentHost`, page `docs/state/services/cells/deployment-host.md`; feature `design/features/gateway/cell-host.md`):
- The host keeps one slot per deployment, changed only by `step`. A deployment has at most one factory start in flight or one runtime holding its stores in a process.
- `admit` reads the tenancy row every time. A runtime is handed out only on a row read as Serving. Requests that arrive while a start is in flight wait for it; none starts a second one.
- When `admit` or `observe` reads a row that is not Serving, the host calls `close` on the runtime and the slot is Closing. The slot is Idle again only after an unwanted start has come back and `stopped` has resolved, so a deployment that is resumed starts its next runtime after the last one let go of its stores.
- A start runs in its own task, so a request that goes away does not cancel it. A start that fails or panics refuses with `Unavailable` every request that asked for it or waited while it was in flight, whether or not the row left Serving in between; the next request starts again. Each start has its own outcome, marked from the start's result alone. A request keeps the outcome of the start it asked for or joined until it is answered, and the host checks it, under the lock that marks outcomes, whenever that request is about to start, join or wait: a request whose start failed never starts or waits for another, whatever happened to the row or the slot in between. It is still handed a runtime that is already running, and still refused `Misdirected` when the row is not Serving. A start that comes back unwanted is closed and its waiters read the row again. A request that waits for an old runtime to stop is not refused by that runtime's fate; it reads the row again.
- The host starts tasks and calls `close` only after it has released its lock, so a task dropped at process shutdown cannot wait on the host. A runtime whose `stopped` panics counts as stopped. A runtime whose `close` panics leaves its slot Closing for the life of the process.
- The host puts no time bound on a start or a stop. The factory must bound `start`, a runtime must bound `stopped`, and a caller puts its own deadline on `admit`.
- A runtime keeps running when its row is replaced by another Serving row (a higher placement epoch, or a suspend and resume the host never read). A runtime therefore must not keep the row's placement epoch or revision; `admit` answers from the row it has just read.
- A panic in a runtime's `close` stays with that deployment: every other deployment found by the same observation is still closed, and the host still waits for the one that panicked to stop before its slot is free.
- A read is applied only if its revision is not below the last one applied to that slot (no row counts as below every revision). An older read is read again, three times at most, then refused `Unavailable`. A failed read is refused `Unavailable` and changes nothing.
- No slot is made for a deployment whose row is not Serving, so requests for unknown deployments hold no memory. A slot, once made, is kept for the life of the process: it holds the last revision applied.
- The composition calls `observe` on each wake of `ChangeNotify` (scope `tenancy`) and on a poll. The host does not read the clock.
- Idle runtimes are not stopped: a deployment's runtime does background work without requests. Stopping an idle one is a later policy with its own model.

Postgres isolation, in the adapter only (`nessa-postgres/src/roles.rs`):
- Each deployment has a role `nd_<id>` (`NOLOGIN`, `NOINHERIT`, no other attribute, member of nothing). `DeploymentRole::ensure` makes it and marks it (`COMMENT ON ROLE`). It refuses a role of that name that carries no mark, since it cannot show what such a role owns or was granted, and a marked role that has since gained an attribute, a membership, `CREATE` on the database, or that the login role inherits, directly or through another role (`pg_has_role(current_user, role, 'USAGE')`).
- The cell's login role is the only creator of schemas. `ensure_schema` on a deployment's pool has the login role run `CREATE SCHEMA ... AUTHORIZATION nd_<id>`, and only for a name that `DeploymentSchemas::belongs` to that deployment (`d_`, `r_`, `u_`, `s<store>_`; a store name never ends in `h`, which marks the hashed long form); another name, or a schema another role owns, is refused. The role has no `CREATE` on the database. It owns its schemas and everything in them, and reaches no other deployment's schema and not `c_<cell>`.
- A deployment's stores take connections from `DeploymentRole::pool`, a view of the shared cell pool. The pool sets the role on the connection at checkout (`SET ROLE nd_<id>`; `RESET ROLE` for the cell's own handle), before the caller sees it. This replaces `SET LOCAL ROLE` per transaction (P3-1a): a statement outside a transaction and a transaction a library opens itself (the record store) run under the role too, and no adapter can forget it. A connection whose role cannot be set is closed, never handed out. An idle connection already under a role is reused without setting it again. A dropped role's connections fail closed, and its name is never made again: a deployment that comes back is a new `DeploymentId`. A connection goes back to the pool outside a transaction; `tokio_postgres::Transaction` does that on drop.
- The deployment's lease keeps its own two connections (`LeaseConnections::open_as`), under the role and outside the quota, so a keep-alive never waits behind the deployment's own work.
- The login role is a member of each `nd_<id>` with `SET` and without `INHERIT`, so it has no table privileges of its own. It needs `CREATEROLE` and owns the database (or holds `CREATE` on it), and must not be a superuser: `ensure` refuses a login that has the role's rights without `SET ROLE`. Postgres 16 or later (`GRANT ... WITH INHERIT FALSE, SET TRUE`). Roles are cluster-wide: one cluster's `nd_` roles belong to one cell's login role.
- Each deployment has a checkout semaphore (a quota) on the shared pool, at least 1 and below the pool's size. It is taken before the pool's own permit, so a deployment at its quota waits without holding a connection. One deployment has one quota on a pool while any handle or checked-out connection of it lives; a different size is refused until they are gone. The cell's own store (tenancy) has a pool of its own (4 connections), so a suspend never queues behind tenants. With a gateway process per organization (decision 26) each process opens its own connections with its deployment's role; `DeploymentRole::pool` and its quota serve a process that holds several deployments, which no composition does today.
- A refused privilege is `PostgresError::Denied` (SQLSTATE 42501).
- The roles guard against our own mistakes (a wrong schema name, a handle passed to the wrong runtime). They are not a sandbox for SQL an organization controls; no such SQL exists.

Shared cell components and their deployment key:

| Component | Key |
|---|---|
| `WorkloadIdentity` | replica certificate names `<cell>.replicas.nessa.internal` (`CellId::replica_name`); sandbox names as §1.5 (`<InstanceKey>.sandboxes.<deployment>.nessa.internal`); the relay wire `ask` gains `deployment` before `epoch` |
| Egress (P2-5) | the token claim `deployment` must equal the deployment in the caller's workload name (m1); rows live in `u_<deployment>`; provider keys come from that deployment's `SecretStore` slice |
| Sandbox controller (P2-6) | every sandbox row and label carries `(deployment, conversation)`; dispatch goes only to a sandbox labelled with the conversation's deployment |
| `BlobStore` | key prefix `deployments/<deployment>/blobs/<digest>`; no cross-deployment dedup |
| `ChangeNotify` (Postgres) | one channel per schema (`n_<deployment>`), empty payload |
| Telemetry | every span and log has `nessa.deployment`; prompt and tool text are never logged (a canary test) |
| Web cookies | `__Host-` cookies per deployment host; org-controlled HTML (MCP app UIs, previews) only from `<deployment>.usercontent.<domain>`, a separate registrable domain |
| Process-global statics | `scripts/architecture/tenant-globals.mjs` (in `pnpm architecture`): every `static` in the product code of `nessa-server` and of each workspace crate it links, of any type (`LazyLock`, `OnceLock`, `Mutex`, atomics, semaphores, `thread_local!`), must be in the allowlist there, by file, name and declared type, with what deployments share through it (`nothing`, `numbers`, `capacity` or `cache`) and why that is safe. A new one fails CI, and so do a listed one whose type changed, a second static of the same name in one file, and an entry whose static is gone. Crates from other repositories (`event-stream`, `pty-runtime`, `shepherd`) are not read. The `capacity` entries are the process-wide caps and gates one deployment could hold against another in a shared process. With a gateway process per organization (decision 26) no two deployments share a process, so none of them moves; the check stays, so a later shared process starts from a known list |

### 2.10 Placement (P3-2)

```rust
#[async_trait]
pub trait PlacementFeed: Send + Sync + 'static {             // router side
    async fn snapshot(&self) -> Result<PlacementSnapshot, PlacementError>;
    fn watch(&self) -> BoxStream<'static, PlacementUpdate>;  // lossy; may repeat and reorder
    async fn resolve(&self, key: &RouteKey, at_least: PlacementEpoch) -> Result<Option<DeploymentPlacement>, PlacementError>;  // reads the authority
}
#[async_trait]
pub trait PlacementStore: Send + Sync + 'static {            // control plane; the authority
    async fn replica(&self, cell: &CellId, replica: &SlotId, address: &RouteAddress, expected: Option<PlacementEpoch>) -> Result<PlacementEpoch, PlacementError>;
    async fn set_weight(&self, cell: &CellId, replica: &SlotId, weight: u16, expected: PlacementEpoch) -> Result<PlacementEpoch, PlacementError>;
    async fn place(&self, deployment: &DeploymentId, cell: &CellId, expected: Option<PlacementEpoch>) -> Result<PlacementEpoch, PlacementError>;
    async fn remove(&self, deployment: &DeploymentId, expected: PlacementEpoch) -> Result<PlacementEpoch, PlacementError>;
    async fn register_key(&self, deployment: &DeploymentId, public_key: [u8; 32]) -> Result<(), PlacementError>;
    async fn alias(&self, alias: &HostName, deployment: &DeploymentId) -> Result<(), PlacementError>;   // vanity names
}
```

Guarantees:
- **One sequence.** The authority draws every epoch from one sequence, so each change (a placement, a removal, a cell's replicas or weights, a new binding) takes an epoch above every earlier change of any kind. A cell's 421 epoch `n` is the epoch of the placement change the cell last committed, and `resolve(key, n)` means "the authority at or after that change": it answers also when that change is the newest one.
- **Compare and set.** Every change names the epoch it expects: the cell's for `replica` and `set_weight`, the deployment's for `place` and `remove`. `None` means "never seen". A mismatch is `Stale { epoch }` with the current epoch; a thing that does not exist is `NotFound`.
- **Cells.** `replica` registers a replica's address in a cell and creates the cell at its first replica. A new replica starts at weight 0; a known one keeps its weight when its address moves. A cell holds at most `MAX_CELL_REPLICAS`: the store answers `Full` for one more, so the authority never makes a cell a reader would refuse. `place` refuses a cell that has not registered (`NotFound`).
- **Removal.** `remove` leaves a tombstone at its epoch. Placing the deployment again names that epoch.
- **Names and keys.** `register_key` and `alias` bind to a placed deployment (`NotFound` otherwise), are idempotent for the same deployment, and answer `Taken` for any other, also after the first deployment was removed.
- **Feed.** `watch` may lose, repeat and reorder; a subscriber that applies what it delivers converges on `snapshot`, also after it fell behind (the memory feed replays the current state to a subscriber that lagged; the Postgres feed reads current state above its cursor). `watch` never ends by itself: a read that fails is tried again at the next poll, and `snapshot` and `resolve` are where a caller sees the error. `resolve` reads the authority and answers `Stale { epoch }` with the authority's newest epoch when that is below `at_least`, and `NotFound` when the authority has had no change at all.
- The contract suite (`nessa_placement::application::contract_tests::placement_contract`, on the memory and Postgres adapters) covers each line above, that weight 0 is never picked, and that K maps to exactly one deployment. Proportional picks, reorder and redelivery are exhaustive unit tests of the pure functions.
- The shared vectors `protocol/router/vectors.json` (host to key; updates to cache; cache + key + pick to decision; wire values with the verdict of the schema and of a decoder) are run by the Rust tests and checked against `protocol/router/v1.json` by `scripts/router-vectors.test.mjs`; the Worker (P3-2b, not built yet) must run them too. The decoder accepts nothing the schema refuses, because the schema file is the one owner of the wire shape: every `decode_*` function in `nessa_placement::infrastructure::wire` parses the text with a plain reader in which no key has a special meaning (`infrastructure::schema::parse`), checks the value against its definition in `protocol/router/v1.json`, and only then reads it. `infrastructure::schema` compiles the whole schema file when it loads and refuses a keyword, an argument or a `$ref` it cannot follow, a definition that names itself, and a pattern that the two regular-expression dialects could read differently. The Worker must check values with a schema validator in the same way. The fixed wire cases pin the Rust schema reader to the reference validator, one or more per keyword the wire definitions use (the 1024-replica bound has its own test on both sides), and the reader's own tests cover the rest; a test also changes every accepted case (an object as a list, a field more, a field less, text for a number and the reverse, other text, the JSON library's wrapper keys) and requires that nothing wrapped decodes. A field given twice in one object is refused by the plain reader, in the schema file too, so no decoder picks between two values. The replica bound is written once in the schema (`$defs.Replicas.maxItems`); `MAX_CELL_REPLICAS` must equal it, and a test on each side fails when a second bound appears or the two numbers differ. Where the schema accepts what a decoder refuses (a number's range or integral form, a repeat, a name that is an address), the case says so.

Adapters:
- memory (`nessa_placement::infrastructure::MemoryPlacement`);
- the Postgres control-plane store and feed (`nessa-postgres/src/placement.rs`, schema `cp`): every change locks the one sequence row, so epochs commit in order and the feed's poll by "epoch above my cursor" misses nothing;
- a Cloudflare Worker (`deploy/router-worker/`), whose KV is a cache only. A control-plane job fills it, and `resolve` is an authenticated `GET /v1/placement/resolve` on the control plane.

A cell asked for a deployment it does not serve answers 421 before the upgrade, with `Nessa-Placement-Epoch: <n>`, the `placement_epoch` of its tenancy row (the placement change it last committed, or 1 when it never served the deployment). The router then calls `resolve(key, n)` and retries once. Otherwise it answers 503 with `Retry-After`.

Drain (`drain(replica, window_ms)`, through the cell admin API):
1. `set_weight(r, 0)`.
2. The replica sets `draining`. `Leadership` stops acquiring. The replica releases every lease it holds and closes those sockets with 4010 and `retryAfterMs` uniform in `[0, window_ms/2]`. It keeps relaying sockets that a stale router still sends.
3. At the end of the window, it closes the rest with 4010 and exits.

### 2.11 Admin cost control (P3-3)

```rust
// crates/nessa-model-egress/src/application/usage_query.rs: reads u_<D> only
pub struct UsageWindow { pub organization: String, pub from_ms: u64, pub to_ms: u64 }
pub enum UsageGrouping { Organization, Team, Person { team: Option<String> } }
pub struct UsageTotal { pub key: String, pub cost: CostMicros, pub requests: u64, pub turns: u64, pub conversations: u64 }
pub struct UsageTotals { pub rows: Vec<UsageTotal>, pub total: UsageTotal, pub as_of_ms: u64 }  // every group, ordered by key; the whole under the same filter; the store clock at the read
#[async_trait]
pub trait UsageQuery: Send + Sync + 'static {
    async fn summary(&self, window: &UsageWindow, by: &UsageGrouping) -> Result<UsageTotals, EgressStoreError>;
}
// UsageTotals also carries reconciled_through: Option<UtcDay> and unattributed: CostMicros (the window's provider_days)
// crates/nessa-model-egress/src/application/reconcile.rs
pub struct ReportAccess { pub provider: EgressProvider, pub key: ProviderKey, pub scope: String }   // admin credential, and the workspace (Anthropic) or project (OpenAI) only Nessa uses
pub struct ReportAccount { pub payer_kind: PayerKind, pub payer_group: String, pub access: ReportAccess }
#[async_trait]
pub trait ProviderUsageReport: Send + Sync + 'static {       // adapters in infrastructure/usage_reports/: Anthropic cost report, OpenAI costs, fake
    async fn day(&self, access: &ReportAccess, day: UtcDay) -> Result<Option<ProviderDay>, ReportError>;  // None = not final yet
}
pub struct ProviderDay { pub cost: CostMicros }
#[async_trait]
pub trait ReportAccounts: Send + Sync + 'static { async fn accounts(&self) -> Result<Vec<ReportAccount>, EgressStoreError>; }
#[async_trait]
pub trait ProviderDays: Send + Sync + 'static {              // on Ledger; the reconciler is the only writer
    async fn last_day(&self, days: &PayerDays) -> Result<Option<UtcDay>, EgressStoreError>;
    async fn first_day(&self, days: &PayerDays, proposed: UtcDay) -> Result<UtcDay, EgressStoreError>;  // kept once in provider_day_starts; an account with no row starts there
    async fn record(&self, days: &PayerDays, day: UtcDay, provider: CostMicros) -> Result<DayRecorded, EgressStoreError>;  // Written(DayRecord) | Already | Open | Ahead
}
// nessa-issues::application::ports::IssueStore gains:
fn activity(&self, organization: OrganizationId, from_ms: i64, to_ms: i64) -> IssueFuture<'_, Vec<IssueActivity>>;
pub struct IssueActivity { pub owner: Owner, pub actor: Actor, pub created: u32, pub closed: u32 }  // closed = StatusChanged to done|canceled in the window
// nessa-conversation::application::ports::ConversationCreations (a port of its own until ConversationStore exists), on LocalConversationStore:
fn creations(&self, organization: &OrganizationId, from_ms: u64, to_ms: u64) -> ConversationFuture<'_, Vec<CreationCount>>;
pub struct CreationCount { pub owner: Owner, pub creator: PrincipalId, pub count: u32 }
```

`usage.summary` is put together in the gateway handler `crates/nessa-gateway/src/product/usage.rs` (P3-3) from three sources: `UsageQuery`, `IssueStore::activity` and `ConversationCreations::creations`. `nessa-model-egress` reads none of the conversation or issue stores (m6).

**Rules (P3-3a).**
- The ledger answers groups and whole in one statement, so one snapshot, with the store clock at the read as `as_of_ms`.
- The root group is the organization, as in `budget.*`: with `by=team` what it owns directly has no row (it is in the total), and it is not a team filter (`budget_subject_not_found`). Each page is its own read: rows and total of one page agree, pages of a changing ledger need not. Only charged rows count (`LedgerOutcome::charged`: `settled` and `forfeit`). A `provider_refused` row is written for refusals the egress makes itself as well as the provider's, costs 0, and is not counted.
- The handler joins the three sources by subject and pages the joined rows by subject key, 1000 a page; the cursor is the last key. A subject with work and no spend has a row, so the ledger cannot page.
- `activity` counts a close as a `statusChanged` entry from an open status to a closed one, and leaves out what a tracker did. `creations` counts by the owner a conversation was made for, in the default app namespace.
- Refusals: `invalid_request`, `usage_window_too_long`, `budget_subject_not_found` (the team filter), `budget_store_unavailable` (any of the three sources).
- Feature file: `design/features/gateway/usage-summary.md`.

**Reconciliation (P3-3c).** A `Scheduler` job (`reconcile_provider_days`) runs on the leader, hourly. For each report account it takes the UTC days from the day after its last written day (at most 31 a run; an account with no day yet starts at the last final day, which the ledger keeps as its first day until it is written) to the last day over for 48 hours, in order, and asks `ProviderUsageReport::day`; a day with no final report, an open permit or a failed report stops that account until the next run. Model: [UsageReconcile](../../state/services/gateway/usage-reconcile.md). Feature file: `design/features/gateway/usage-reconcile.md`.
- `ProviderDays::record` is one transaction: refuse (`Open`) while the store clock is inside the day or any permit admitted in the day is open, and (`Ahead`) a day that is not the one after the account's last row; read the ledger's `SUM(cost_micros)` for the payer, provider and day; insert `provider_days(organization_id, payer_kind, payer_id, provider, day, provider_micros, ledger_micros, unattributed_micros, carried_micros, checked_at_ms)`; only if the insert landed, add `unattributed_micros = max(0, provider - ledger - carried in)` to the **organization** account's `settled` for the day and month the store clock gives. Carried in is the day before's `carried_micros`, and the day's own is `min(ledger, max(0, ledger + carried in - provider))`: the ledger counts a request on the day it was admitted and the provider may bill it on the next. A row is written once and never rewritten. Both tables are in `provider_days.sql`, part of the ledger schema and also run when a local ledger is opened, so a ledger made before them gets them.
- For the org account, `CountersMatchLedger` is `settled == SUM(cost_micros) + SUM(unattributed_micros)`, the second sum over the rows whose `checked_at_ms` is in that period.
- It records the metric `nessa.egress.reconcile_drift_micros` (provider minus ledger) per written day and warns when the drift is over max(1 %, $1). The audit event waits for `AuditSink` (P2-3 stage 3).
- Report accounts are an operator file until the secret store carries them: `<namespace>/egress/report-accounts.json` (or `NESSA_EGRESS_REPORT_ACCOUNTS`), `{"finalAfterMs"?, "everyMs"?, "accounts": [{"payerKind": "team"|"organization", "payerGroup", "provider": "anthropic"|"openai", "adminKey", "scope"?}]}`, unknown fields refused, and so are a payer and provider named twice, one workspace or project named for two payers whatever their keys, and one admin key's default scope named for two payers (for OpenAI also the whole organization beside a project). Each payer needs a provider scope only Nessa uses: an Anthropic workspace (cost is reported per workspace, not per key; `""` is the default workspace) or an OpenAI project (`""` is the whole organization).
- Adapters: Anthropic `GET /v1/organizations/cost_report` (`x-api-key` admin key, `group_by[]=workspace_id`, amounts in cents as decimal text), OpenAI `GET {base}/organization/costs` (admin key as bearer, `project_ids`, amounts in dollars). Both use the egress's provider base URLs. Amounts are parsed as decimal text and rounded up to the micro-dollar; a credit is taken off the day's sum, which is never under zero.
- `usage.summary` answers `reconciledThrough` (the earliest of the last written days of the report accounts the file names now, null when there is none or one has no day yet; the composition gives the ledger the accounts in `UsageWindow::payers`) and `unattributedMicros` (the window's days, absent under a team filter).
- The job runs where the leader opens the ledger, which today is a local deployment; a shared deployment gets it with its ledger (P2-H).

## 3. The ledger row

The table is `u_<D>.model_usage`. Hosted reaches it through `NESSA_LEDGER_DATABASE_URL`, and no restore ever copies it.

Locally every `u_<D>` table (`model_usage`, `budget_accounts`, `cost_limits`, `budget_refusals`, `turn_revocations`) is in one SQLite file, `<namespace>/egress/ledger.sqlite`. `<namespace>` is the serving namespace (`nessa_gateway::env::paths::namespace_directory`), which is one local deployment, so the file needs no deployment key. 5a adds `paths::egress_ledger(namespace)` beside `paths::gateway_lock`.
- Owner: `composition/egress.rs` creates and opens it (`nessa egress serve`, or in-process locally). Nothing else opens it.
- It is outside the live root of a local restore. That root is `<destination>/live` (`restore_command.rs:101-107`), and accept refuses an occupied live root (`accept_quarantine` -> `layout.occupied(&live)` -> `LiveOccupied`, `nessa-backup/src/application/restore.rs:583-589`, `infrastructure/quarantine.rs:601-603`), so the restore promotes into a new root and never touches the namespace's `egress/`.
- The backup inventory does not include it, and the serving install (`serving_restore.rs`, which copies the restored stores into the namespace) does not copy it.
- Nothing in the gateway deletes it. It is deleted only with the namespace. A restore keeps it, and its rows written before the restore carry the old incarnation (§13).

```sql
CREATE TABLE model_usage(
  request_id uuid PRIMARY KEY,
  store_incarnation uuid NOT NULL, conversation_id text NOT NULL, turn_id text NOT NULL, run_epoch bigint NOT NULL,
  provider_request_id text,
  organization_id text NOT NULL, owning_group_id text NOT NULL,
  initiator_id text NOT NULL, origin_kind text NOT NULL,
  payer_kind text NOT NULL, payer_id text NOT NULL, payer_fallback boolean NOT NULL,
  provider text NOT NULL, model text NOT NULL,
  uncached_input bigint, output bigint, reasoning bigint, cache_read bigint,
  cache_write_5m bigint, cache_write_30m bigint, cache_write_1h bigint, cache_write_12h bigint,
  unsplit_input bigint, unsplit_ceiling text CHECK (unsplit_ceiling IN ('uncached','cache_write_5m','cache_write_30m','cache_write_1h','cache_write_12h')),
  server_tool_uses bigint,
  cost_micros bigint NOT NULL, reserved_micros bigint NOT NULL, price_version text NOT NULL,
  outcome text NOT NULL CHECK (outcome IN ('settled','forfeit','refused_budget','refused_key_removed','provider_refused')),
  admitted_at_ms bigint NOT NULL, settled_at_ms bigint);
-- indexes: (organization_id, admitted_at_ms), (owning_group_id, admitted_at_ms), (initiator_id, admitted_at_ms),
--          (payer_kind, payer_id, admitted_at_ms), (store_incarnation, conversation_id, turn_id)
```

`request_id` is a UUIDv7 that the egress mints per upstream request. It stays unique across restores, because a restore never rolls the egress back.

The outcomes:
- `forfeit`: the request was forwarded and its usage is `Missing`. The cost is the reservation.
- `provider_refused`: a 4xx or 5xx came before any stream, or the model has no price. The cost is 0.
- `refused_*`: the cost is 0.

The wire shape is `ModelUsageRow` in `protocol/product/v1.json`, returned by `modelUsage.list` (grant `usage.read`). Stress and P3-3 read the row as it is.

Deleted (P2-5a PR 2c-3): `token_usage`, `UsageLedger`, `TurnUsage`, the usage flush (`record_settled_usage`, which ran before an unfinished mark was cleared and before an owner transfer), and `nessa-conversation/src/application/service/usage_ledger.rs`. Outcome row S1b is retired; N-P5-1 replaces it. A metadata file made before keeps an unused `token_usage` table (no schema version change, per CODING_STANDARDS); nothing reads or writes it.

## 4. Requests that never reach the ledger

Requests with an invalid token are telemetry only (`nessa.egress.token_refused{reason}`). They get no row: no attribution field can be trusted for them.

## 5. Budget accounts and limits

Tables in `u_<D>`:
- `cost_limits(scope_kind, scope_id, period_kind, limit_micros, set_by, set_at_ms)`, plus one revision row;
- `budget_accounts(scope_kind, scope_id, period_kind, period_start, settled_micros, reserved_micros, version)`;
- `budget_permits(request_id, accounts[], period_keys[], reserved_micros)`;
- `budget_refusals(store_incarnation, conversation_id, turn_id, scope_kind, scope_id, period_kind, period_end_ms, at_ms)`, primary key `(store_incarnation, conversation_id, turn_id)`;
- `turn_revocations(store_incarnation, conversation_id, turn_id, run_epoch, at_ms)`, primary key `(store_incarnation, conversation_id, turn_id, run_epoch)`.

The applicable accounts of a turn are always the organization, the team when `TurnAccounts.team` is `Some` (the direct owner only), and the person (the initiator).

`admit(&AdmitRequest)` runs as one transaction: `IMMEDIATE` on SQLite, `FOR UPDATE` on Postgres.
1. Read the store clock and compute the period keys.
2. Return `Revoked` if a `turn_revocations` row exists for `(run.store, conversation, turn, run_epoch)`.
3. `SELECT` every applicable account row, `ORDER BY key FOR UPDATE`, creating any that are missing.
4. Read `cost_limits` inside the lock.
5. For every account that has a limit, require `settled + reserved + reserve <= limit`. Otherwise, insert the `budget_refusals` row and a `refused_budget` ledger row with cost 0, and return `Refused`.
6. Insert the permit with **every** applicable account, and add `reserved += reserve` on **every** applicable account, whether or not it has a limit (R2-M2). Return `Admitted{periods}`.

`settle(row)` runs in one transaction:
1. Insert the row `ON CONFLICT (request_id) DO NOTHING`.
2. On the permit's own accounts and period keys, move the reservation: `reserved -= permit.reserved` and `settled += row.cost`.
3. Delete the permit.

A limit write updates `cost_limits` and bumps the touched account rows' `version` in the same transaction.

Invariants:
- **`HardCapAtEveryAdmission`** (CostLimits model): lock, then check, with the limit read inside the lock. Its control "Book counters only on accounts that have a limit; a limit set mid-period then sees zero spend" breaks it.
- **`CountersMatchLedger`**: for each account and period, `settled == SUM(cost_micros)` over the rows admitted in that period, for limited and unlimited accounts alike (with §2.11's unattributed term on the org account).
- **`BudgetBound`** (ModelEgressBudget): settled spend is at most the limit plus the reservation shortfall bound.

The organization limit counts all of the organization's spend. Falling back from a keyless team to the org key is a payer rule, never a budget rule.

Methods: `budget.list/set/remove` (grant `budget.manage`) are implemented by P2-5. P3-3 adds only `usage.summary`, reconciliation and the UI.

## 6. Refusal wire

| Where | Shape | Who acts |
|---|---|---|
| egress -> agent: bad token | 401, provider `authentication_error`; the `TokenRefusal` reason goes in the metric only | the agent re-runs its helper |
| egress -> agent: budget | 403 `permission_error`, message `nessa_budget_exhausted` (Anthropic and OpenAI shapes in `turn-token.schema.json#/$defs/EgressRefusalBody`); a `refused_budget` row; a `budget_refusals` row | as built (P2-5a 2c-2c): before it answers, the egress tells the leader through `BudgetRefusalWatch::refused` (at most `REFUSAL_WATCH_WAIT`, 5 s); the leader records the refusal on that turn's session record (`SessionChange::TurnOutcome`, first outcome stays) and stops the turn; model `gateway-budget-exhausted`. A hosted egress (separate process) tells nobody yet: reading `budget_refusals` on wake is the follow-up |
| egress -> agent: key removed | 403 `permission_error`, `nessa_key_removed`; a `refused_key_removed` row with the turn's payer | the turn fails; the next turn's admission picks the org key (`payerFallback: true`) |
| leader -> client | `ConversationMessage.budgetExhausted: ConversationBudgetExhausted{scope, period, periodEndMs}` | the person resumes after an admin raises the limit or the period ends |
| product errors | `ConversationErrorCode` adds `profile_required` (a team chat has no profile), `profile_not_usable`, `model_account_missing`, `owner_required` (hosted: a person cannot own a conversation, m8), and `sandbox_reset_denied` (P2-6); plus `BudgetErrorCode`, `ProfileErrorCode` (with `profile_forbidden`, 5b), `ConnectorErrorCode` (with `connector_forbidden`, 5b), `ModelAccountErrorCode`, each with its `*RevisionConflictDetails`; `ChannelErrorCode` adds `owner_required` and `profile_not_usable` for `channel.create` and `owner.transfer` (5b) | — |

Both agents retry a 403 (`scripts/agent-launch/pinned-agents.test.mjs` checks the retry; the attempt counts were observed while settling it and are not asserted): Claude ACP 0.76.0 runs its helper again before each retry and gave up after 11 attempts with `authentication_failed`; Codex ACP 1.12.0 retries without running its helper and ended the turn after 6 attempts. So nothing may rely on the agent stopping after one 403: the leader ends a budget-refused turn itself (row above), a key-removed turn is retried by the agent until it gives up, and every retry the egress refuses is one more zero-cost row. `modelBudget` and `ConversationModelBudget` are deleted. The leader never parses the agent's failure text.

## 7. AgentLaunchSpec and the delivery path for each agent

| | Claude (ACP 0.76.0) | Codex (ACP 1.12.0) |
|---|---|---|
| credential and endpoint | `ANTHROPIC_BASE_URL = [ModelBaseUrl, "/anthropic"]` (identity env); `NESSA_TOKEN_HELPER = [TokenHelper]` (runtime env) and `apiKeyHelper = "\"$NESSA_TOKEN_HELPER\" anthropic"` merged into ACP `session/new` `_meta.claudeCode.options.settings` by the leader from `HarnessHost::model_credential_helper` (the leader cannot see the runner's places, so the shell reads the path the runner set) | `model_provider=nessa`, `model_providers.nessa = {base_url=[ModelBaseUrl, "/openai/v1"], wire_api="responses", requires_openai_auth=false, auth={command=TokenHelper, args=["openai"], refresh_interval_ms=HELPER_TTL_MS}}`, written by the launcher as `<native_home.path>/config.toml` (`codex_config_file`), which `SessionSettings::Codex.codex_delivery = ConfigFile` names |
| native home | `CLAUDE_CONFIG_DIR=/var/lib/nessa/agents/claude` | `CODEX_HOME=/var/lib/nessa/agents/codex` |
| removed credentials | `ANTHROPIC_API_KEY`, `CLAUDE_CODE_OAUTH_TOKEN`, `ANTHROPIC_AUTH_TOKEN` | `OPENAI_API_KEY`, `CODEX_API_KEY` |
| copy-out | `projects/**/*.jsonl` | `sessions/**/*.jsonl` |
| runtime env | `CLAUDE_CODE_API_KEY_HELPER_TTL_MS`, `DISABLE_TELEMETRY=1`, `DISABLE_ERROR_REPORTING=1`. `DISABLE_AUTOUPDATER` and `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC` stay the SDK binding's (`ClaudeAcpProvider::LAUNCH_VARIABLES`): a `HarnessLaunch` name the spec also set would be refused, and `harness_host.rs` checks the two sets never meet | none of its own: the binding's `CODEX_CONFIG` (model, hooks) is unchanged |
| proxy env (both, runtime env) | `HTTPS_PROXY = HTTP_PROXY = [EgressProxy]` and the lowercase `https_proxy`, `http_proxy` (curl reads only the lowercase `http_proxy`), `NO_PROXY = no_proxy = RUNNER_NO_PROXY`, `GIT_CONFIG_COUNT=1`, `GIT_CONFIG_KEY_0=http.proxy`, `GIT_CONFIG_VALUE_0=[EgressProxy]` | same |

How each launcher resolves the placeholders:
- **Runner:** `ModelBaseUrl = RUNNER_MODEL_BASE_URL`, `TokenHelper = /opt/nessa/bin/nessa-token-helper`, `Workspace = /workspace`, `TurnHome = /run/nessa/turns/<run>/home`, `EgressProxy = RUNNER_EGRESS_PROXY`. The runner sets the same proxy variables for every background task it starts, not only for turns (R2-M9).
- **Local launcher:** the persisted egress listen address, the gateway's helper, the conversation's workspace and the usual home. `EgressProxy` resolves to the empty string, and a variable whose whole value resolves to empty is not set. The native home is `<namespace>/agents/<agent>`, passed to `process_environment`, never the person's own `CLAUDE_CONFIG_DIR` or `CODEX_HOME`: those hold the person's own sign-ins, which never enter a team chat, and the launcher writes `config.toml` there.

The spec's `fingerprint` names the launch the leader sent, so a runner can tell two specs apart. It does not replace the SDK's launch and restoration fingerprints, which decide whether a saved agent session can be resumed.

`CODEX_DELIVERY` is held once (m5). The pinned test settled it as `ConfigFile`: Codex ACP 1.12.0 asks its app server whether sign-in is needed before `session/new`, and the app server reads only its own config, so a provider entry in `CODEX_CONFIG` alone is refused with "Authentication required"; the adapter reads no `-c` arguments. `launch_spec` copies the const into the field, and every launcher and the scripted agent read only the field and the file `codex_config_file` renders. The runner rebuilds the file from the template on every run (§1.5 native home).

`--settings` is never passed. The scripted agent (`scripted-agent.mjs` plus `scripted-model.mjs`, P2-5) reads `ANTHROPIC_BASE_URL` and `session/new._meta.claudeCode.options.settings.apiKeyHelper`, and for Codex the provider in `$CODEX_HOME/config.toml`, which is where Codex ACP 1.12.0 takes it from. It reads nothing else. Like the pinned agents, it retries a 403: Claude runs its helper again each time and gives up after 11 attempts; Codex tries 6 times without the helper.

Delivery tests:
- Pinned-binary tests against `fake-model-provider.mjs` (`scripts/agent-launch/pinned-agents.test.mjs`, started with the arguments, `process_environment` and config file that `examples/launch.rs` prints from `launch_spec`, with a dead `EgressProxy` and the model on loopback; the test stands in for the SDK binding only for the Claude `_meta` model and Codex's `CODEX_CONFIG` model): the helper's token is seen; a 401 re-runs the helper once; a 403 is retried as above; Codex with the provider only in `CODEX_CONFIG` is refused at `session/new`.
- The fingerprint is equal across two initiators.
- No removed credential appears in the process env.

OpenCode is refused with `profile_agent_unsupported`.

## 8. Turn-token claims and the term

The schema is `protocol/internal/turn-token.schema.json`. The format is `nt1.<claims>.<sig>`: an Ed25519 signature by the deployment's `DeploymentSigner` over `SIGNING_DOMAIN || body`. The token is never stored. The claims are `TurnTokenClaims` (§1.2). `storeIncarnation` and `runEpoch` together are the `LeaseTerm`. `exp` is at most one lease TTL.

**Mint.** The leader mints only for a run that is live at its own term, and only when `MintRequest.storeIncarnation` and `epoch` equal its own. Otherwise it answers `incarnation_mismatch` or `epoch_mismatch`.

**Verify.** The egress checks, in this order:
1. the signature;
2. `exp`;
3. `deployment` equals the deployment in the workload name (m1);
4. `workload` equals the mTLS peer;
5. `storeIncarnation == EpochView.store` (`incarnation_mismatch`), where `EpochView` is the egress's cached term for that deployment, dropped on a `ChangeNotify` wake on its lease scope (§2.1);
6. `runEpoch >= cached epoch`, with one refresh when the token's epoch is above the cache;
7. inside `admit`, the revocation check for `(storeIncarnation, conversation, turn, runEpoch)`.

Models: ModelEgress `NoForeignToken`, `DeadTokenOnlyWhileCacheStale`, `PayerFixedAtTurnStart`; HostedRestore `NoZombieEgress`, `NoStaleRowApplies`.

As built (P2-5a 2c-2a, `design/features/gateway/turn-tokens.md`):
- The signature is `DeploymentSigner::sign(TURN_TOKENS, body)`, the length-framed domain `SIGNING_DOMAIN` and the body; the egress checks it with the signer's public row (`StoredTurnTokenCheck`, read once from the secrets reader). There is no turn-signer file.
- A sandbox's mint (`TeamTurnTokens`) answers only for the turn running in that conversation now: the runner names the turn with the run's `RunBound` execution, and the leader mints only when the conversation's running invocation is that execution and its saved `TurnFactsRecord` names an agent of the requested provider (`run_not_live`, `model_account_missing` otherwise); `runEpoch` above the term is `epoch_mismatch`. `workload` is the sandbox's workload name, `exp` one lease TTL.
- The leader sends `RunBound` as each turn starts on a sandbox run (an invocation hook calls `LeaseHold::turn_starting`): with the launch when it is bound first, on every adopt, and on the next tick when the hub refused it. The run table owns it (`RunTable::bind`).
- Step 4's mTLS peer is the one DNS name of the client certificate on `NESSA_EGRESS_WORKLOAD_LISTEN`, a sandbox workload name of this deployment, verified against the sandbox root only. A caller with no certificate, another root's, or another sandbox's never reaches the provider. The egress answers there as `egress.<deployment>.nessa.internal` with a certificate it issues itself from the sandbox root (server auth only, renewed at half its life), and the runner's model forwarder trusts only that root for that name, whatever host `NESSA_MODEL_EGRESS_URL` names.

## 9. Runner <-> leader frames

The schema is `protocol/internal/sandbox-runner.schema.json`. The Rust mirror is `nessa-protocol::sandbox_runner` (P2-6). The schema is the authority for every frame.

- `hello` carries `storeIncarnation`.
- `adopt` carries `storeIncarnation`, `workloadCertificate` and `egressPolicy`. The runner adopts only its boot incarnation, and only upward in epoch.
- `refused.reason` includes `foreignIncarnation`.
- `egressPolicy` (leader -> runner) carries the allow set (§11) and its revision.
- `egressConnection` (runner -> leader) is sent once per CONNECT attempt and recorded in the turn's changes audit.
- `gitCredential.mint`, `gitCredential.issued` and `gitCredential.refused` serve the git credential helper `/opt/nessa/bin/nessa-git-credential` over `GIT_CREDENTIAL_SOCKET`, answered from `GithubInstallationTokens`.
- `launch.agent` is §1.2's `AgentLaunchSpec`.
- The native home is fixed (§7). Copy-in and copy-out go through `/var/lib/nessa-runner/native/<agent>`.
- Turn and task uids reach only `127.0.0.1:7480` and `127.0.0.1:7481`. An nftables owner match drops every other packet of those uids, whatever its protocol (TCP is reset). The runner uid is default-deny too.
- `InstanceKey` and `WorkloadName` carry `inc8`.

The turn-token frames (`turnToken.mint`, `.issued`, `.refused`) ride this channel unchanged, with a `request` correlation id.

In Rust (P2-6.0) the channel is two enums, `RunnerFrame` (runner -> leader) and `LeaderFrame` (leader -> runner); `ack` and `keepalive` are in both. Each enum adds the `type` tag to a frame body when it encodes and removes it when it decodes, so a body struct keeps `deny_unknown_fields` and never carries the tag itself (§1.2's `MintRequest` has no tag of its own; `MintAnswer` and `GitCredentialAnswer` are tagged enums and encode themselves). A frame is at most `MAX_FRAME_BYTES`; an unknown `type` is `FrameError::UnknownType`. `sandbox_runner::fingerprint()` is the SHA-256 of the schema with sorted keys and no spaces. Tokens, keys, passwords and the presigned upload URL are `Secret`, whose `Debug` shows nothing; `MintAnswer` and `HelperAnswer` hide their token the same way. A field the schema requires is required when decoding, even where it may be `null`, and every body refuses a field the schema does not name. Harness bytes (`input`, `output`, `taskEnded`) are `nessa_protocol::lease::Data`, base64 of at most `lease::MAX_DATA_BYTES`, and a frame is at most `lease::MAX_FRAME_BYTES`, the same bounds as the lease channel. `tests/sandbox_runner.rs` validates a sample of every frame against the schema and decodes it back.

## 10. Successor turns

On adoption, P2-6 kills runs below the new epoch, and `resume_owed` queues a successor turn (`resume_turn` and `resume_turn_at`, `nessa-agent-engine/src/agent_execution/agents/resumption.rs:672-768`). `resume_turn_at` copies the predecessor's `InvocationRecord.host_facts` into the successor's record unchanged. Admission never recomputes facts for a turn whose `Resumption` names a predecessor: payer, accounts, initiator and origin kind stay the same (m4). The successor mints a new token under the new term.

A `Continued` turn (a usage-limit continuation, `scheduled_messages.rs`) is not a successor: it is a new turn, admitted afresh with facts of its own, so it pays whoever pays at its admission.

This is the ModelEgress `SuccessorInheritsFacts` action. Its probe "Recompute the payer for the successor turn after a leader change" breaks `PayerFixedAtTurnStart`. After a restore, the successor's id is derived again from its predecessor and may repeat. Its `u_<D>` rows are told apart by `store_incarnation` (§5, HostedRestore `NoStaleRowApplies`).

## 11. Network reach, the sandbox CA and the egress allow set

| Dialer | Target | Listener | TLS terminator | Credential |
|---|---|---|---|---|
| Browser / desktop / CLI / phone | `https://A` (`NESSA_PUBLIC_ORIGIN`), `/session` | gateway `NESSA_PORT` behind the front (Fly `tls+http` / Caddy) | front | cookie (pages) or bearer (`session.authenticate`) under `ServedOrigin` |
| Runner (in sandbox) | `wss://A/v1/sandbox-runner` | gateway, bearer-class route (Host = A, no Origin), relayed by a standby to the leader | front | bootstrap token `nsb1` (first hello), session token `nss1` (later); both carry `storeIncarnation` |
| Model forwarder (runner, `127.0.0.1:7480`) | `NESSA_MODEL_EGRESS_URL` (`https://egress.A`). In P2-H one egress process serves the cell's one deployment. In P3 one egress process per cell serves its N deployments: every `egress.A` of the cell reaches it, and it keeps an `EpochView`, a `ModelKeys` and a `u_<D>` handle per deployment, chosen by the token's `deployment` claim after that claim is checked against the workload name (§8 step 3) | `nessa egress serve`, its own process | **the egress itself**: raw TCP passthrough at the front (Fly service `handlers = []`; Caddy `layer4`) | mTLS sandbox workload certificate (sandbox root CA only) plus the turn token |
| Turn and task uids | `127.0.0.1:7480`; the CONNECT proxy `127.0.0.1:7481`, through `HTTPS_PROXY`/`HTTP_PROXY`/git `http.proxy` | runner | none (CONNECT tunnels carry end-to-end TLS) | none; the allow set comes from `egressPolicy` |
| git in the sandbox | an allowed git host through the CONNECT proxy | — | git host | `nessa-git-credential` -> `gitCredential.mint` -> installation token of the bound profile's GitHub App connector |
| Standby replica | leader `NESSA_RELAY_ADDRESS:7443` | P2-2 relay | relay (rustls) | replica workload certificate (replica CA; sandbox certificates fail both the roots and `peer_is_named`) |
| Leader | sandbox provider API, IdP, blob store, KMS | — | remote | platform secrets (§12.2) |
| Egress | provider APIs | — | remote | `ModelKeys` from `SecretStore` |
| Central OAuth callback host | the leader of the deployment named in the state, over `LeaderRoute` | callback host `https://callback.<cell domain>/oauth/callback` | front | none; the state's nonce selects the attempt (§2.4) |
| Control plane (P3) | cell admin API `protocol/cell/v1.json` | cell | cell (mTLS) | `WorkloadIdentity` kind `control-plane` |

Deleted: `NESSA_RUNNER_ENDPOINT`, `runner.<A>`, the "egress + leader only" allowlist, and the "Ed25519 signed state" callback credential.

### 11.1 Sandbox root CA (R2-M8)

The sandbox CA is a **separate self-signed root**. It is not an intermediate of the replica CA.
- The egress trust store holds only this root.
- The leader relay's roots never include it.
- The operator makes it with `openssl` (`docs/guides/hosted-gateway/`). The AWS stack's gateway unit makes one on the instance when the store holds none (`deploy/aws/cdk/lib/boot/gateway-boot.sh`).
- `nessa deployment import-sandbox-ca --cert <pem> --key <pem>` (P2-H thread H-B, in `composition/deployment_command.rs`) is the only writer of its key. It writes `SecretStore` cell scope subject `sandbox-root-ca`, sealed with the cell KMS key named by `NESSA_CELL_KMS_KEY_ID`. This is a `KeyWrap` adapter instance bound to that key and used only for cell scope. The per-org keys never seal cell-scope secrets.
- P2-3 builds `SecretStore` and `KeyWrap` now, with one KMS key per org. The cell scope and the `KeyWrap` bound to the cell key are asks of P2-3 (§18); H-B builds this command on them.
- Running the command again replaces the key. Certificates already issued stay valid until they expire (at most 24 h), and the egress trusts both roots for that long.

### 11.2 Sandbox egress allow set (R2-M10, option a)

For each conversation, the leader derives:
- `nessa_sandbox::egress::DEFAULT_HOSTS`, a fixed list in code of public package registries on 443: the npm registry, PyPI and its file host, crates.io with its sparse index (`index.crates.io`, which cargo reads by default) and its static host, and the Go module proxy and checksum database;
- plus the `host` of each `ConnectorKind::GithubApp` connector attached to the conversation's bound profile.

Each candidate passes Cedar `sandbox.egress` (§14) before it goes into `egressPolicy`. `EgressHostPolicy::decide` answers an `EgressVerdict` (`Allowed{policies}`, `Forbidden{policies}`, `NotPermitted`, `NoConversation` or `Unavailable`), and `EgressAllowSet::derive` records each one through `SandboxAudit::egress` as an `EgressDecisionEvent {conversation, candidate, verdict}` before acting on it. An `Unavailable` verdict, or a decision the audit did not record, fails the whole set (`EgressError`), so no host is let in without its evidence. The leader sends a new `egressPolicy` before a bound turn's input, and before a background task's launch, when what a derivation would read (each candidate host with the policy's answer for it) differs from what the last policy on that connection was derived from, which is how a changed binding, connector, owner or policy reaches the runner; a policy that cannot be derived is sent empty (state page [gateway-sandbox-egress-refresh](../../state/services/gateway/sandbox-egress-refresh.md)). No method edits the set. Admin-managed hosts get rows only when triggered (recorded decision 15).

### 11.3 Hosted person-owned chats

Hosted refuses person-owned conversations (M18, m9). It does this with two Cedar forbids in `profiles.cedar` over the context key `hosted` (§14), which P2-H's hosted composition sets with `CedarConversationAccessPolicy::hosted()` (5b builds the switch and its tests; no composition sets it before H-B): `hosted.no_person_owner` on `channel.create` and `owner.transfer`, and `hosted.no_person_conversation` on `conversation.act` and `attachment.keep` over a person-owned conversation, which closes every other way a person's chat would start or run (a new chat outside a project, a fork, an agent's thread). It is answered as `owner_required` (`ConversationErrorCode`, and `ChannelErrorCode` for the channel and transfer methods). P2-H's hosted composition test asserts it and builds nothing of its own.

## 12. ServedOrigin and the hosted configuration

### 12.1 Origin rules

A Host other than A answers 421, except `/health`. Host is compared with A's authority exactly as `NESSA_PUBLIC_ORIGIN` spells it, ignoring ASCII case, so a spelled default port (`A:443`) is refused like any other Host. A local client on the cell's own machine reaches the gateway through A as well (`nessa call --gateway https://A`): a loopback Host is refused, and in public mode the gateway neither prints the loopback sign-in link nor publishes its local endpoint record, so it may listen on a non-loopback address (`NESSA_HOST=0.0.0.0`) behind its TLS front. Page routes require Origin = A and the cookie `__Host-nessa-session`. Bearer routes (`/session`, `/v1/sandbox-runner`, and the ticket routes `/attachments`, `/mcp-resources`) need Host = A and either no Origin, Origin = A, or one of the local origins the desktop shell and a development window use (`tauri://localhost`, a loopback `http(s)` origin): the credential on these routes is in-band, so the Origin is defence in depth and the desktop app's window can still reach a hosted gateway. Cookie routes admit Origin = A only. Spoofed `X-Forwarded-*` headers are ignored. HSTS is sent on pages. P3-2 moves `PublicOrigin` into `nessa-deployment::domain` when one cell serves many hosts.

### 12.2 Config and env (the one table)

R = required in a hosted cell, O = optional, — = must be unset in hosted. Owner = the module that defines and reads it.

| Name | Owner | Hosted | Notes |
|---|---|---|---|
| `NESSA_STAGE` | `nessa-gateway::env::stage` | R `prod` (CI cell `ci`) | |
| `NESSA_HOST` | `env::environment` | R `0.0.0.0` / `::` | allowed only with `NESSA_PUBLIC_ORIGIN` |
| `NESSA_PORT` | `env::stage_port` | R `7420` | behind the TLS front |
| `NESSA_DATA_DIR` | `env::environment` | R `/data` | per-replica scratch only |
| `NESSA_PUBLIC_ORIGIN` | `core::served_origin` (P2-H) | R | `https://team.example.com` |
| `NESSA_CELL_ID` | `composition::hosted` (P2-H) | R | `CellId` label; telemetry and sandbox labels |
| `NESSA_DEPLOYMENT_DATABASE_URL` | `env::environment` (P2-2) | R secret | `sslmode=verify-full` |
| `NESSA_DEPLOYMENT_ID` | P2-2 | R | |
| `NESSA_REPLICA_SLOT` | P2-2 | R | Fly machine id label; VPS `a`/`b` |
| `NESSA_LEASE_TTL_MS` | P2-2 | O (10 000) | |
| `NESSA_LOCAL_LEASE_TTL_MS` | `env::environment` (eval T0) | O (3 600 000) | refused with `NESSA_DEPLOYMENT_DATABASE_URL`; tests shorten it |
| `NESSA_RELAY_LISTEN` | P2-2 | R `[::]:7443` | |
| `NESSA_RELAY_ADDRESS` | P2-2 | R | `<machine>.vm.<app>.internal:7443` |
| `NESSA_WORKLOAD_IDENTITY_DIR` | P2-2 `leader_relay::FileIdentity` | R | `/run/nessa/workload` (secret files) |
| `NESSA_IDENTITY_ISSUER`, `_CLIENT_ID` | P2-4 `env::hosted_identity` | R | every setting and refusal: [membership sources](../../state/services/auth/auth-membership-sources.md#settings) |
| `NESSA_IDENTITY_PROVIDER`, `_ADMIN_ROLE`, `_SCOPES`, `_ORGANIZATION_CLAIM`, `_ROLE_CLAIM`, `_API_URL` | P2-4 | O | |
| `NESSA_IDENTITY_ORGANIZATION` | P2-4 | R if `workos` | |
| `NESSA_IDENTITY_MEMBERS`, `_FIRST_ADMIN` | P2-4 | R if `oidc` has no organization | `roster` and the first admin's email |
| `NESSA_IDENTITY_USER_POOL_ID` | P2-4 `nessa-cognito-aws` | R if `cognito` | `<region>_<id>`; the issuer must be `https://cognito-idp.<region>.amazonaws.com/<pool id>`; signs with the `AWS_*` keys below or the instance role; IAM actions: [membership sources](../../state/services/auth/auth-membership-sources.md#cognito) |
| `NESSA_IDENTITY_API_KEY`, `_TOKEN_AUDIENCE` | P2-4 | R (key: secret) if `workos` | |
| `NESSA_BLOB_ENDPOINT`, `_BUCKET`, `_REGION` | P2-3 S3 adapter | R | R2: `https://<acct>.r2.cloudflarestorage.com`, region `auto` |
| `NESSA_BLOB_ACCESS_KEY_ID`, `_SECRET_ACCESS_KEY` | P2-3 | R secret | scoped to the bucket |
| `NESSA_KMS_KEY_ID`, `NESSA_KMS_REGION` | `nessa-kms-aws` (P2-H) | R for a shared deployment | the org's key; a shared deployment without it does not start, a local one seals with key files in `<auth>/secret-keys/` |
| `NESSA_CELL_KMS_KEY_ID` | `nessa-kms-aws` (P2-H) | R | the cell key; seals cell-scope secrets only (§11.1) |
| `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`, `AWS_SESSION_TOKEN` | `nessa-kms-aws` | O secret | set together, or left out to sign with the instance role; IAM: `kms:Encrypt` and `kms:Decrypt` on those two keys only (a verify-only process is denied Decrypt when the encryption context's `subject` is one of `PRIVATE_SUBJECTS`: `deployment-signer` or `rotating-signer`) |
| `NESSA_KMS_ENDPOINT` | `nessa-kms-aws` | O | another KMS endpoint (the stress fake); default `https://kms.<region>.amazonaws.com` |
| `NESSA_RESTORE_WINDOW_HOURS` | `composition::hosted` (P2-H); read by P2-3's collector | R once the collector exists | nothing reads or writes it yet (§18 ask 5); the stack's boot script will write it from the database's backup retention |
| `NESSA_LEDGER_DATABASE_URL` | P2-5 `nessa-model-egress` | R secret | `u_<D>`; never copied by a restore |
| `NESSA_MODEL_EGRESS_URL` | P2-5 | R | `https://egress.A`, one per deployment origin; in P3 every deployment's `egress.A` reaches the cell's one egress process (§11) |
| `NESSA_EGRESS_LISTEN` | P2-5 `nessa egress serve` | R | the egress listen address; the stress `egressProxy` fixture passes `127.0.0.1:<port>` |
| `NESSA_EGRESS_CERTIFICATE_TTL_SECS` | `nessa egress serve` (eval T0) | O (86 400) | how long the egress's workload certificate lasts, 60 to 604 800 seconds; tests shorten it |
| `NESSA_EGRESS_ANTHROPIC_URL`, `NESSA_EGRESS_OPENAI_URL` | P2-5 `nessa egress serve` | O | the upstream bases (`https://api.anthropic.com`, `https://api.openai.com/v1` when absent); the stress fixture points them at `fake-model-provider.mjs` |
| `NESSA_SANDBOX_PROVIDER` | P2-6 | R `fly` (`local-process` only with `NESSA_STAGE=ci`) | |
| `NESSA_FLY_APP`, `NESSA_FLY_API_TOKEN` | P2-6 Fly adapter | R (token secret) | |
| `NESSA_TELEMETRY` | `composition::telemetry` (P2-H edit) | O `otel` | `config.json` telemetry is ignored in hosted |
| `OTEL_EXPORTER_OTLP_ENDPOINT`, `_HEADERS` | `nessa-telemetry` OtelSink | O (secret headers) | standard names |
| `NESSA_CELL_ID` (cell process) | `env::cell` (P3-1) | R for `nessa cell` | the cell's id; names the tenancy schema `c_<cell>` |
| `NESSA_CELL_DATABASE_URL` or `NESSA_CELL_TENANCY_FILE` | `env::cell` (P3-1) | R, exactly one | the cell's Postgres database (secret), or a SQLite file for a cell of one machine |
| `NESSA_CELL_LISTEN`, `NESSA_CELL_DEPLOYMENTS`, `NESSA_CELL_SOCKETS` | `env::cell` (P3-1) | R for `nessa cell serve` | the front's address behind the TLS front; the directory of `<deployment>.env` settings files; a short absolute directory the cell owns, where each launched gateway gets its own socket directory |
| `NESSA_CELL_GATEWAY`, `NESSA_CELL_GATEWAY_ARGUMENTS` | `env::cell` (P3-1) | O | the gateway program (default: the cell's own) and its arguments (default `server`) |
| `NESSA_SERVICE_GENERATION`, `NESSA_SOCKET_DIR`, `NESSA_INSTANCE` | desktop host | — | refused in hosted composition |

A hosted cell is the AWS stack `Nessa` (`deploy/aws/cdk`). There is no container image and no cell manifest: the stack's boot script `deploy/aws/cdk/lib/boot/gateway-boot.sh` installs the gateway from its release and is the only writer of the env file `/etc/nessa/gateway.env`, from the stack's own outputs. The KMS names it writes are `NESSA_KMS_KEY_ID`, `NESSA_CELL_KMS_KEY_ID` and `NESSA_KMS_REGION`. The sandbox rows above name the Fly provider; a cell on AWS uses the EC2 provider and the names in `docs/guides/hosted-gateway/`.

## 13. Restore semantics for each deployment

| Deployment | What a restore does |
|---|---|
| Local (laptop, own Cloud Box) | The staged backup restore (`BackupRestore`). When accept names the serving namespace, it holds the namespace lock (refused as `NamespaceOccupied` while a gateway serves it), writes a fresh `<namespace>/deployment.incarnation`, then `<namespace>/backup/accepted-restore.txt` (`restore_command.rs`), before the restored gateway starts (R2-M4). An accept that finds the same pointer already written changes nothing, so repeating it keeps the incarnation. The first start after it writes another fresh one before it replaces the first database, also when the same copy is installed a second time. The local egress file `<namespace>/egress/ledger.sqlite` is outside the restore's live root and is kept (§3), so its rows written before the restore carry the old incarnation and never apply to the restored turns. An accept that names no namespace serves nothing and writes no term. |
| Hosted cell of one (P2-H) | `nessa deployment adopt-restore --source-url <scratch> --confirm <D>` (§13.1) |
| Piece-3 cell of N (P3-1) | The same command and code path with N > 1. Only `d_<D>`/`r_<D>` of the named deployment are copied, other deployments are untouched, and `u_<D>` is never restored. |

### 13.1 adopt-restore, in place, per deployment (HostedRestore model)

1. **Freeze.** The operator stops D's replicas (scale to 0, or `TenancyState::Suspended` in P3) and D's egress work: in P2-H the egress process scales to 0; in P3 the cell's egress refuses D's requests while D is not `Serving`. Then they restore the cell database to T **into a scratch database**. A paused process may survive the freeze: a zombie replica may still hold the live lease at epoch E, a process of one of D's sandboxes may still hold a turn token of the old term, and an egress that serves D may still hold D's old term in its cache.
2. The command joins as an admin replica and acquires the live lease. Its `grant.epoch` is E + 1, strictly above every live epoch.
3. **Destroy before the copy (R3-M2).** The command destroys D's instances: `SandboxProvider::list_deployment(D)`, then `destroy` on each until its `state` is Gone. After an `Uncertain` answer the command polls `state` (§2.5 case 10), and it does not go on while any instance is not Gone. Old keys retire; new keys carry the new `inc8` (`NoRetiredKeyAsked`); restored sandbox records wake later from their snapshots under new keys. Once this step ends, no process holds a turn token of the old term, so the egress's cached term cannot let one through after the copy (`NoZombieEgress`; the probe "Destroy after the copy, with the egress term cached" breaks it).
4. `adopt_restore(grant, source)` runs in one transaction on the cell database:
   - it replaces `d_<D>` and `r_<D>` with the scratch copies, which roll every copied fence and the lease row back to T;
   - it writes the lease row as `(fresh store_incarnation, grant.epoch)`;
   - it raises every fence in the copied schemas to `grant.epoch` (R2-M3);
   - it clears `leader_route`;
   - it notifies D's lease scope (`ChangeNotify`, channel `n_<D>`) when it commits.

   The command then releases the lease and records `deployment.restored` in `AuditSink`. A zombie at E now fails every store fence, its tokens fail the incarnation check, and its runner commands fail the runner's incarnation check (`NoZombieAfterCutover`, `OneControllerPerEpoch`, `NoZombieEgress`). The control probe "Write T's epoch + 1 as the restored epoch" breaks the first two.
5. `BrowserSessionStore::remove_all(RemovalReason::Restored)`. The leader admits nobody until `DirectoryFeed` has caught up (`NoRevokedSession`, `NoRemovedMember`).
6. The egress starts (P2-H), or resumes D (P3), before the replicas. Every egress that serves D drops its cached term for D on the `ChangeNotify` wake on D's lease scope that the copy's commit sends, and reads it again before it forwards for D. The ledger `u_<D>` keeps the spend after T (`LedgerKeepsSpend`). Its refusal and revocation rows carry the old incarnation, so they never apply to restored turns (`NoStaleRowApplies`).
7. The blob collector's grace is at least the restore window (`BlobsResolve`).
8. The replicas start. The first acquire takes `grant.epoch + 1`.

As built (H-B): the command checks the source with `restorable` between steps 2 and 3. It keeps the lease through step 5, because ending the sessions is a write to a fenced store at `grant.epoch`, and releases it last; `deployment.restored` is written right after the copy.

Smoke: `deployment check`, then one sign-in and one turn. The HostedRestore baseline is 1059 states, with 16 probes.

## 14. Cedar (every policy written out; each action listed once)

### 14.1 Namespace `Nessa` (`crates/nessa-auth/src/adapters/cedar/schema.json`, `policies.cedar`; P2-5 appends)

Schema: the actions `usage.read` and `budget.manage`, each with `appliesTo {principalTypes:["Actor"], resourceTypes:["Resource"], context:{}}`. `credential.manage` is unchanged and gates `modelAccount.get/setKey/clearKey`. `organization.same` already forbids cross-org access.

```cedar
// An organization's usage and cost limits belong to its admins: an active
// admin who manages this gateway's credentials. Room in a limit is decided in
// Rust (ADR 803); Cedar decides only who may read and set limits.
@id("usage.read")
permit (principal is Nessa::Actor, action == Nessa::Action::"usage.read", resource is Nessa::Resource)
when { principal.active && principal.role == "admin" &&
       principal.grants.contains({ action: "credential.manage", resourceId: resource.id, organizationId: resource.organizationId }) };

@id("budget.manage")
permit (principal is Nessa::Actor, action == Nessa::Action::"budget.manage", resource is Nessa::Resource)
when { principal.active && principal.role == "admin" &&
       principal.grants.contains({ action: "credential.manage", resourceId: resource.id, organizationId: resource.organizationId }) };
```

Evaluator tests: a member with the grant is refused; an inactive admin is refused; a foreign org is refused; an admin is allowed.

### 14.2 Namespace `NessaConversation` (`crates/nessa-conversation-stores/src/infrastructure/access_policy/cedar/schema.json`, which P2-5 then P2-6 append to; new policy files `profiles.cedar` (P2-5) and `sandboxes.cedar` (P2-6))

Schema additions:
- Entities:
  - `Profile { organization: String, owner: Entity Owner, ownerIsRoot: Bool }`
  - `Connector { organization: String, connectorId: String, owner: Entity Owner, ownerKind: String, ownerIsRoot: Bool, kind: String }`
  - `EgressHost { organization: String, host: String, port: Long, origin: String }`, where origin is `"default"` or `"connector"`.
- `Ask` context, all optional:
  - `actorRole: String` (`"admin"` or `"member"`, copied from the membership);
  - `profile: { owner: Entity Owner, ownerIsRoot: Bool, connectors: Set<String> }`, the profile as read now;
  - `connector: { connectorId: String, ownerKind: String, owner: Entity Owner, ownerIsRoot: Bool }`;
  - `hosted: Bool`;
  - `teamProfiles: Bool` (the gateway binds team chats to profiles).
- Actions:
  - `profile.read`, `profile.manage` and `connector.attach`: Person -> Profile;
  - `connector.read` and `connector.manage`: Person -> Connector;
  - `conversation.set_profile`, `conversation.steer` and `conversation.choose_runtime`: Person -> Conversation;
  - `connector.use`: AgentTurn -> Connector;
  - `sandbox.reset`: Person -> Conversation;
  - `sandbox.egress`: Conversation -> EgressHost.

The conversation-schema `usage.read`, `model_account.read/manage` and the `ModelAccount` entity are deleted.

An admin reads every profile and connector of the organization (5b): `profile.manage` and `connector.manage` admit an admin, and what may be changed must be readable, or an admin could change a profile no list shows them.

```cedar
// profiles.cedar (P2-5)
@id("profile.read")
permit (principal is NessaConversation::Person, action == NessaConversation::Action::"profile.read", resource is NessaConversation::Profile)
when { principal.organization == resource.organization &&
       (principal in resource.owner || resource.ownerIsRoot || (context has actorRole && context.actorRole == "admin")) };

@id("profile.manage")
permit (principal is NessaConversation::Person, action == NessaConversation::Action::"profile.manage", resource is NessaConversation::Profile)
when { principal.organization == resource.organization &&
       ((principal in resource.owner && !resource.ownerIsRoot) || (context has actorRole && context.actorRole == "admin")) };

@id("connector.attach")
permit (principal is NessaConversation::Person, action == NessaConversation::Action::"connector.attach", resource is NessaConversation::Profile)
when { principal.organization == resource.organization &&
       ((principal in resource.owner && !resource.ownerIsRoot) || (context has actorRole && context.actorRole == "admin")) &&
       context has connector && context.connector.ownerKind == "group" &&
       (context.connector.owner == resource.owner || context.connector.ownerIsRoot) };

@id("profile.no_person_connector")
forbid (principal, action == NessaConversation::Action::"connector.attach", resource)
when { context has connector && context.connector.ownerKind == "person" };

@id("connector.read")
permit (principal is NessaConversation::Person, action == NessaConversation::Action::"connector.read", resource is NessaConversation::Connector)
when { principal.organization == resource.organization &&
       (principal in resource.owner || resource.ownerIsRoot || (context has actorRole && context.actorRole == "admin")) };

@id("connector.manage")
permit (principal is NessaConversation::Person, action == NessaConversation::Action::"connector.manage", resource is NessaConversation::Connector)
when { principal.organization == resource.organization &&
       ((principal in resource.owner && !resource.ownerIsRoot) || (context has actorRole && context.actorRole == "admin")) };

@id("conversation.set_profile")
permit (principal is NessaConversation::Person, action == NessaConversation::Action::"conversation.set_profile", resource is NessaConversation::Conversation)
when { principal.organization == resource.organization && principal in resource.owner && resource.ownerKind == "group" &&
       !resource.deleted && context has profile && (context.profile.ownerIsRoot || context.profile.owner == resource.owner) };

@id("connector.use")
permit (principal is NessaConversation::AgentTurn, action == NessaConversation::Action::"connector.use", resource is NessaConversation::Connector)
when { principal.organization == resource.organization && context has profile &&
       context.profile.connectors.contains(resource.connectorId) && (principal in resource.owner || resource.ownerIsRoot) };

@id("team_chat.no_person_connector")
forbid (principal, action == NessaConversation::Action::"connector.use", resource is NessaConversation::Connector)
when { resource.ownerKind == "person" };

// Anyone in the owning group may steer a team chat. The steered input is
// recorded with steeredBy; the turn's initiator and payer do not change.
@id("conversation.steer")
permit (principal is NessaConversation::Person, action == NessaConversation::Action::"conversation.steer", resource is NessaConversation::Conversation)
when { principal.organization == resource.organization && principal in resource.owner && resource.ownerKind == "group" && !resource.deleted };

// The owner picks a chat's agent and model (setModel, switchAgent), except in
// a team chat, which runs its profile's (P2-5a PR 2c-1; answered profile_not_usable).
@id("conversation.choose_runtime")
permit (principal is NessaConversation::Person, action == NessaConversation::Action::"conversation.choose_runtime", resource is NessaConversation::Conversation)
when { principal in resource.owner && principal.organization == resource.organization && !resource.deleted };

@id("team_chat.runtime_from_profile")
forbid (principal, action == NessaConversation::Action::"conversation.choose_runtime", resource is NessaConversation::Conversation)
when { resource.ownerKind == "group" && context has teamProfiles && context.teamProfiles };

// A hosted organization gateway keeps no person-owned work (answered owner_required).
@id("hosted.no_person_owner")
forbid (principal, action in [NessaConversation::Action::"channel.create", NessaConversation::Action::"owner.transfer"], resource is NessaConversation::Catalogue)
when { context has hosted && context.hosted && resource.ownerKind == "person" };

@id("hosted.no_person_conversation")
forbid (principal, action in [NessaConversation::Action::"conversation.act", NessaConversation::Action::"attachment.keep"], resource is NessaConversation::Conversation)
when { context has hosted && context.hosted && resource.ownerKind == "person" };
```

```cedar
// sandboxes.cedar (P2-6)
@id("sandbox.reset")
permit (principal is NessaConversation::Person, action == NessaConversation::Action::"sandbox.reset", resource is NessaConversation::Conversation)
when { principal in resource.owner && principal.organization == resource.organization && !resource.deleted };

@id("sandbox.egress")
permit (principal is NessaConversation::Conversation, action == NessaConversation::Action::"sandbox.egress", resource is NessaConversation::EgressHost)
when { principal.organization == resource.organization && !principal.deleted && (resource.origin == "default" || resource.origin == "connector") };
```

Rules in Rust, not Cedar:
- `sandbox.reset` while a turn is running is refused as `turn_running`. That is about state, not about who may act.
- Whether a request fits a limit is capacity (§5).

Where "a person's own sign-ins never enter a team chat" is enforced:
1. the `connector.attach` forbid;
2. the `connector.use` forbid, at every call;
3. structurally: the team connector resolver reads only org-scope subjects, and the GitHub tools in a group-owned conversation take `GithubInstallationTokens`, never `GithubTokenVault`.

Tests: a Cedar unit test for each permit and forbid, with each forbid also tested while its permit is artificially widened.

`hosted.no_person_owner` has an evaluator test for each creation path:
- `conversation.create` in a person channel;
- `channel.create` for a person;
- `owner.transfer` to a person.

`conversation.create` gets its owner from its channel. P2-5b adds a composition test that every creation path in `crates/nessa-gateway/src/product/conversation.rs` reaches the forbid when `hosted` is set.

## 15. Where the wire lands (R2-B1 and the lead's call)

- **PR B (P2-0) adds only new `$defs` to `protocol/product/v1.json`**: the 52 definitions named in the PR B description. It adds no manifest method, edits no existing def, and has no `x-landsIn`. New defs that no method uses do not change `ProductMethod`, so `dispatch_authorized` (`crates/nessa-gateway/src/product/socket.rs:2332-2813`, an exhaustive match, owned by P2-2) still compiles. The generators run clean: PR B commits `product.ts`, `product-shapes.ts` and `product/generated.rs`.
- **`docs/design/logical-gateway/pending-wire.json` (P2-0)** holds everything else, keyed by the owning phase:
  - `methods`: manifest entries;
  - `surfaceHints`: `surface-hints.json` entries;
  - `edits`: `addProperty`, `appendEnum` and `setListWhole` on existing or new defs.

The entries move with their handlers, so the PR of the thread that builds a handler moves that handler's entries. `pending-wire.json` keys entries by phase, and within a phase a thread moves only its own:

| Thread | Methods | Edits |
|---|---|---|
| P2-5a | `budget.list/set/remove`, `modelUsage.list`, `modelAccount.get/setKey/clearKey` | `ConversationMessage.budgetExhausted`, `ConversationMessage.turnFacts`, `ConversationErrorCode` += `model_account_missing`; `x-whole` on `BudgetListResult.limits` (`crates/nessa-model-egress/src/domain/budget.rs#MAX_COST_LIMITS`) |
| P2-5b | `profile.list/save/remove/attachConnector/detachConnector`, `connector.list/create/remove/authorize/revoke`, `conversation.setProfile` | `OwnerTransferParams.profileId`, `ConversationErrorCode` += `profile_required`, `profile_not_usable`, `owner_required`; `x-whole` on `ProfileListResult.profiles` (`crates/nessa-conversation/src/application/agent_profiles.rs#MAX_PROFILES`) and `ConnectorListResult.connectors` (`crates/nessa-mcp-authorization/src/application/team_connectors.rs#MAX_TEAM_CONNECTORS`) |
| P2-6d | `conversation.resetSandbox` | `ConversationView.sandbox`, `ConversationErrorCode` += `sandbox_reset_denied` |
| P3-3a | `usage.summary` | none |

The shared `ConversationErrorCode` entry of P2-5 lists four values. The first of 5a and 5b to merge moves only its own values and their sentences, and leaves the rest in the entry for the other.

The rule, which has the same shape as the allowlist:
- The handler's PR moves its entries into `manifest.json`, `surface-hints.json` and `v1.json`, together with the handler, the dispatch arm in `socket.rs` (which P2-5, P2-6 and P3-3 may edit because they consume P2-2), the constant each `x-whole` names, and every struct-literal site of an edited def (for example `nessa-projection/src/projection.rs`). It deletes the moved entries from `pending-wire.json` in the same PR.
- Nobody adds to `pending-wire.json` after PR B. The file is deleted when it is empty.
- A wire change found during a build is an edit to `v1.json` or to that phase's own pending entries, made in the PR that needs it, and it updates this file in the same PR.

Evidence that each move must carry its handler: PR B's simulation moved every entry and ran the generators and the architecture check clean. `cargo check -p nessa-gateway` then failed only on the non-exhaustive match in `socket.rs` (PR B description).

## 16. Stress harness ownership and step existence

The phase plan owns its step names and assertions. The harness (fixture registry, scripted model, fake provider, enterprise org, chaos driver) is P2-5's, built by thread 5.0.

| File | Owner (phase row) |
|---|---|
| `verification/desktop/scripts/lib/stress-fixtures.mjs`, `stress-fixtures/{oidc,modelProvider,egressProxy,enterpriseOrg,connectorHost}.mjs`, `lib/enterprise-org.mjs`, `lib/fake-model-provider.mjs`, `lib/fake-oauth-rotating.mjs`, `lib/fake-slack.mjs`, `lib/enterprise-chaos-plan.mjs`, `chaos-actions/`, `scripts/mcp-test-server/{scripted-agent,scripted-model,scripted-scenario}.mjs`, `scenarios/{stress,enterprise}.mjs`, `scenarios/enterprise/P2-5.mjs` | P2-5 |
| `lib/local-sandbox-host.mjs`, `stress-fixtures/sandboxHost.mjs`, `scenarios/enterprise/P2-6.mjs`, `chaos-actions/{sandboxCrash,runnerZombie,lostStart}.mjs` (inside P2-5's directory, added under consumes) | P2-6 |
| `stress-fixtures/publicOrigin.mjs` (the TLS front), `lib/hosted-cell.mjs` (the fake bucket of `sandboxHosted`), `lib/run-authority.mjs` (the run CA) | P2-H |
| `lib/hosted-gateway.mjs` | P2-4 |
| `stress-fixtures/secondOrg.mjs`, `two-tenant-cell.mjs`, `lib/tenant-cell.mjs`, `scenarios/enterprise/P3-1.mjs` | P3-1 |
| `stress-fixtures/router.mjs` | P3-2 |

Special steps (`phase-table.mjs`):
- `SPECIAL_STEPS` keeps the steps that have no file (`models`, `es-contract-suite`).
- `SPECIAL_STEP_PATHS` maps `two-replica` and `enterprise-chaos` (`verification/desktop/scripts/enterprise-chaos.mjs`) to their files.
- `stepExists` uses `stepPath`.

**Step-existence rule (R2-M6).** `phaseChecks` requires every step in a row to exist on every PR of that phase.
- PR B creates every new step file of every new row as a not-built stub: 32 step files, plus `enterprise-chaos.mjs`. All of them are in P2-0's `stubs` and in the owning phase's `creates`, and on the `source-comments.mjs` allowlist.
- A step stub pushes `"<step>: not built (thread <t>)"`. It never passes vacuously.
- The chaos driver stub exits 1.
- A thread replaces the stubs of its own steps.
- A row may name only steps that exist after PR B, or that its own first PR creates in that same PR.
- A stub has no `plan` export, so it is not in the default plan: a step joins the plan only through its file's `plan` export (`verification/desktop/scripts/lib/stress-steps.mjs:26-28`). The thread that builds a step adds its `plan` export in the same PR.

**A done phase has no placeholder step (R3-M5).**
- Every stub carries the placeholder marker of its phase: `export const placeholder = "<phase>"` in a step or the chaos driver. Building a step deletes the marker.
- Every `phases.json` row has `done`, `true` or `false`. After PR B only P2-0 is `true`.
- `phase-table.mjs` (`doneViolations`, run by `treeChecks`, so by `pnpm architecture` on every PR) fails when a row is missing `done`, and when a row with `done: true` names a step whose file does not exist or still carries the marker (`PLACEHOLDER`). The fixture test is in `phase-table.test.mjs`.
- The PR that finishes a phase sets its row's `done: true`. The check then holds it to having replaced every stub of the phase. Each brief's "Done when" says so.

P2-4's row is not changed by PR A. The phone sign-in rows (`nativeHostedSignIn`, the phone sites) are added after P2-4 merges, by the phone follow-up's own first PR (R2-M7).

The step `payerFixed` asserts two things. The held turn's requests after Red's key is removed are `refused_key_removed` rows with payer Red. The next turn is paid by the org (`payerFallback: true`).

Harness as built (P2-5.s):
- **Fixtures.** `lib/stress-fixtures.mjs` loads `stress-fixtures/<name>.mjs` (default export `{ name, needs, start(context) }`). A step names what it needs in its `plan.needs` (single-gateway run) or `pair.needs` (two-replica run); a chaos action in its `needs`. `startFixtures` starts the closure of those names in dependency order, each seeing the handles and environment of those before it. A fixture registers each cleanup with `context.defer` the moment the resource exists, so a start that fails partway is still cleaned up; the registry is the one owner of closing. It throws on an unknown name, a cycle, or two fixtures setting one variable, and on any failure closes what started, newest first. A step reaches a fixture only as `run.stack.fixtures.<name>` or `pair.fixtures.<name>`. The lifecycle is checked by enumerating every acyclic needs graph on four fixtures with every start, conflict and close fault (`lib/stress-fixtures.test.mjs`).
- **Pair steps.** `two-replica.mjs` runs every `stress-steps/*.mjs` file that exports `pair`; a file exports `plan` or `pair`, never both.
- **Scripted model.** `scripted-model.mjs` reads Claude's `ANTHROPIC_BASE_URL`, `CLAUDE_CODE_API_KEY_HELPER_TTL_MS` and the session's `_meta.claudeCode.options.settings.apiKeyHelper`, and Codex's `$CODEX_HOME/config.toml` (`model_provider`, `[model_providers.<id>]` `base_url`, `wire_api`, `[model_providers.<id>.auth]`). Nothing else gives it a credential: with no helper or auth command it has no endpoint, even when a removed credential such as `ANTHROPIC_API_KEY` leaked into its environment. A 401 runs the helper again once; a 403 is retried as §7 says. Concurrent calls share one helper run. The scenario step `model` makes the calls; a turn's ACP usage is the sum of its provider usage unless its `end` sets one.
- **Fake provider.** `lib/fake-model-provider.mjs` answers `/anthropic/v1/messages`, `/v1/messages`, `/openai/v1/responses` and `/v1/responses`, only for keys it minted (`key(account)`), with `request-id`/`x-request-id` = `providerRequestId`.
- **Not run until their owners land.** The `egressProxy` fixture starts `nessa egress serve` and answers `CannotRun` while the binary has no such subcommand, so `enterpriseOrg` does too. The step `enterpriseSmoke` (knob `enterpriseSmokes`, default 1 since P2-5a PR 2c-2b) needs only `modelProvider`: it runs two turns of a team chat typed in the window through the stack gateway's own in-process egress. The `oidc` fixture starts P2-4's `lib/fake-oidc.mjs` (ID-token lifetime from the knob `oidcTtl`, 300 s by default, 30 s in the pair harness); the pair step `hostedFailover` needs it. `enterpriseOrg` seeds with `identity: "local"`; seeding through OIDC comes with the PR that first needs it after P2-4 merges, which adds `oidc` to `enterpriseOrg.needs`.
- **Chaos.** `enterprise-chaos.mjs` plays `--waves` seeded waves of `chaos-actions/<kind>.mjs` (`{ kind, needs, weight, apply(world) }`) on a replica pair, checking after each that a leader answers, its epoch can be read, and it never falls. With zero waves it starts nothing and exits 0. Until P2-5a lands, a plan that picks `egressRestart` ends `CannotRun` (exit 2); `--only leaderKill` runs today.

Harness facts: the enterprise org runs on one-replica Postgres, with the egress as its own process (`nessa egress serve`) in both harnesses. Seeding uses OIDC (P2-4), with `identity: "local"` as the fallback.

## 17. Recorded decisions

The lead adopted round1, round2 and round3 as written, plus the round-2 calls in §15 and §16 and the round-3 calls (the adversary-action rule, the `done` flag). Every other open question takes the recommended answer, recorded here.

1. P2-5 is one phase row. Its build threads are 5.0, 5a, 5b and 5.s, and every PR is titled `P2-5: ...`. Piece-3 ids are `P3-1` to `P3-6`. `titlePhase` is `/^\s*(P2-[0-6H]|P3-[1-6])\s*:/`.
2. Wire lands with its handler, through `pending-wire.json` (§15). P2-0 lands the new `$defs`, the internal schemas, the models, the `term` type and the agent-launch stubs.
3. GitHub: each org registers its own GitHub App (manifest flow). Its private key is in `SecretStore` org scope `github-app`, one row with the App id.
4. Keys, limits and usage are admin-only.
5. `nessa egress serve` is the egress subcommand.
6. Codex delivery is settled by the pinned test before any P2-6 runner work lands: `ConfigFile` (§7).
7. If a team key is removed mid-turn, the rest of the turn is refused (`refused_key_removed`). The payer never switches.
8. Consent attempts die with their leader. Verifiers and pending tokens are never stored.
9. The ledger keeps refused requests as zero-cost rows. Requests with an invalid token are telemetry only.
10. P2-2 keeps `parking.rs` and `nessa-conversation/src/application/service/sending/resumption.rs`. P2-6 edits `parking.rs` under consumes. P2-5 edits the SDK `agents/resumption.rs` (§10) and P2-3's `restore_command.rs` (§13) under consumes, and claims neither.
11. Background tasks are killed on failover (accepted).
12. There is one snapshot at turn end when the workspace changed, debounced to 2 min. The sweep destroys generations older than the record's minus one, and every key of an older incarnation.
13. P3-4 (team-admin roles), P3-5 (moving an org between cells) and P3-6 (Nessa-paid calls) get no rows until they are triggered.
14. The ADR for cells is an amendment to ADR 1705 (a "Piece 3" section), not a new ADR file.
15. The sandbox egress allow set is derived (§11.2). Admin-managed hosts (`sandboxEgress.list/set`, registry doc `sandbox-egress/<org>`) wait for a trigger.
16. Phase rows claim only files the phase creates or deletes, plus ports it owns outright. A file a phase only edits is edited under consumes and is never claimed (R2-M7).
17. Every restore mints a new store incarnation. Everything kept across a restore is keyed with it (§5, §13).
18. The leader writes `u_<D>` (`CostLimitStore`, `TurnRevocations::revoke`) without a leader fence. This is harmless (§0): a compare-and-set on the limits revision, and revocation keys that carry the run's term (m2).
19. Consent: one delivery per attempt, and `prompt=consent` where the provider supports it. GitHub OAuth Apps cannot force a prompt, so their codes count as obtainable by a lure (R3-M1).
20. The local egress file is `<namespace>/egress/ledger.sqlite`, outside the live root, and a local restore keeps it (R3-M3).
21. adopt-restore destroys D's instances before the copy transaction, and every egress that serves D drops its cached term on the lease scope's `ChangeNotify` (R3-M2).
22. In P3 one egress process per cell serves the cell's N deployments, with an `EpochView`, a `ModelKeys` and a `u_<D>` handle per deployment (m6).
23. Each `phases.json` row says whether the phase is done; a done phase names no placeholder step (R3-M5).
24. Every contract model page lists its adversary actions, each a TLA action, with the defence that stops it and a control that removes that defence and breaks a named rule (`scripts/state-docs/adversary-actions.test.mjs`).
25. Asks of phases already in flight are written in §18 and sent to that phase's thread before PR B merges.
26. A cell serves several organizations with one gateway process per organization, not one process for all (Saurav, 2026-12-06). The gateway is built around one process (its environment, signals, listener and files), so a process each reuses it unchanged, and the operating system keeps organizations apart: a crash, a leak or a held gate stays in one organization's process. The cost is memory per organization. `DeploymentHost` (§1.7) holds one process per deployment; §2.9 has the rules.

## 18. Asks of in-flight phases

These contracts change ports and files of phases that are being built now. Each ask goes to that phase's thread before PR B merges (`handoff-p2-3.md` for P2-3). Until an ask lands, the consuming thread uses a local adapter or test double and does not edit the other phase's port.

| # | Phase | Ask | Needed by | Section |
|---|---|---|---|---|
| 1 | P2-3 | `SecretScope::Cell`, and `SecretStore` composed with one `KeyWrap` per scope class: the org's key for deployment, org, person and profile scopes; the cell key for cell scope. Cell context is `{cell, scope, subject}`; the org context stays `{org, scope, subject}`. A per-org key never seals a cell-scope secret, and the cell key never seals another scope | H-B (`import-sandbox-ca`), P2-6 (`WorkloadIssuer`) | §0, §2.7, §11.1, §12.2 |
| 2 | P2-3 | `SecretStore` rows carry a revision, and writes are a fenced compare-and-set: `load(scope, subject) -> Option<(SecretRevision, body)>`, `apply(epoch, scope, subject, expected, body) -> SecretApplied { Applied(rev), Stale(rev), Deposed }`. A read-only handle that needs no leadership, for the egress process | 5a (`ModelKeys`), 5b (`ConnectorCredentials`) | §0, §2.1, §2.2, §2.4 |
| 3 | P2-3 | `ConversationStore`: the column `profile_id` on the conversation row, with a fenced write and a read, for `ProfileBindings` | 5b | §0, §2.3 |
| 4 | P2-3 | `BrowserSessionStore::remove_all(RemovalReason::Restored)`: every session of the deployment, in one call, with the reason recorded | H-B | §13.1 step 5 |
| 5 | P2-3 | The attachments collector reads `NESSA_RESTORE_WINDOW_HOURS` and never deletes an unreferenced blob until that window has passed since it became unreferenced | H-B (`BlobsResolve`) | §12.2, §13.1 step 7 |
| 6 | P2-3 | The S3 `BlobStore` reads `NESSA_BLOB_ENDPOINT`, `_BUCKET`, `_REGION`, `_ACCESS_KEY_ID` and `_SECRET_ACCESS_KEY`, keys objects `deployments/<deployment>/blobs/<digest>`, and never dedups across deployments | H-B, P3-1 | §2.9, §12.2 |
| 7 | P2-3 | `DeploymentSigner` signs Ed25519 over `SIGNING_DOMAIN \|\| body` and gives its public key to a process that is not the leader (the egress) | 5a (`TurnTokenMint`, `TurnTokenVerifier`) | §2.1, §8 |
| 8 | P2-3 | `AuditSink` takes the events `deployment.restored`, `deployment.recreated`, the connector call record `(conversation, turn, run_epoch, connector, initiator, payer)`, the reconcile drift event and P2-6's `SandboxAuditEvent` and `EgressDecisionEvent` (through the `SandboxAudit` port, §2.6.1) | 5b, H-B, P3-3 | §1.4, §2.8, §2.11, §13.1 |
| 9 | P2-3 | `BackupCut` leaves `<namespace>/egress/` out of a local backup, and the serving install never writes there | 5a | §3, §13 |
| 10 | P2-3 | 5.0 edited `restore_command.rs` before P2-3's restore PR (the accept step had not moved): under the namespace lock the accept step writes `<namespace>/deployment.incarnation`, then `backup/accepted-restore.txt`. P2-3 keeps one accept step that writes that pointer, or moves both writes together | 5.0 | §0, §13, decision 10 |
| 11 | P2-3 | P3-3 adds `IssueStore::activity` and `ConversationCreations::creations`, with every adapter, under consumes. P2-3 leaves the port shape open to them | P3-3 | §2.11 |
| 12 | P2-4 | `DirectoryFeed` keeps its cursor in `d_<D>`, so a restore rolls it back to T, and tells the leader when it has caught up; the leader admits nobody before that | H-B (`NoRemovedMember`) | §13.1 step 5 |

As built for asks 1, 2 and 7 (`crates/nessa-secrets`; model `docs/state/services/gateway/deployment-secrets.md`):
- `SecretRef { scope, subject }` is the address. `SecretRevision::ABSENT` (0) is the expected revision of a row that does not exist, so `SecretStore::apply(epoch, &at, expected, &body)` creates and replaces, and `remove(epoch, &at, expected)` deletes; both answer `SecretApplied`. A revision is never given twice in one store, so a row removed and made again does not match a revision read before.
- A body (`SecretBody`) is sealed with a data key of its own (AES-256-GCM). The data key is wrapped by the `KeyWrap` of the row's scope class. `KeyWraps::new(organization, org_wrap, cell, cell_wrap)` is the only chooser, and it hands the adapter one `WrapContext` (class, principal, scope, subject) that both the seal and the wrap bind; a KMS adapter sends `WrapContext::pairs()` as the encryption context.
- `KeyWrap` calls block. Call the store from a blocking thread.
- `SecretStore::reader()` and `SecretReader::new(rows, wraps)` read without a lease. `nessa_sql::SqlReader::{sqlite, postgres}(…, schema)` opens neither the schema nor the fence, refuses `execute`, admits one `SELECT` per `query`, and never commits its transaction. On every read it answers `Unopened` (the reader: no row) until a leader has opened the store, and `SchemaMismatch` when the store is at another version than `schema`. No reader is handed the `deployment-signer` or `rotating-signer` row (`Reserved`). A process that must not write also gets a database role that cannot, and a process that only verifies gets a KMS grant that denies Decrypt for both `PRIVATE_SUBJECTS`.
- `DeploymentSigner::ensure(&store, epoch)` reads the deployment-scope row `deployment-signer`, or makes an Ed25519 key and creates the row; a creator that loses reads the winner's key. It then writes the public key to the sealed row `deployment-signer-public`. Only the signer writes those two subjects. `sign(domain, body)` signs the domain's length (8 bytes, big-endian), the domain, the body's length and the body, so no two domains share a signed message. A public row that does not open, or names another key, is replaced from the private key. `SignerPublic::read(&reader)` gives a verifier; it needs the key service (Decrypt) and no lease. The private key is held by no key service: it is a row sealed like any other, so the gateway's IAM needs only Encrypt and Decrypt.
- The leader composes these in `composition/stores/secrets.rs`: store `secrets` among the leader's SQL stores, `DeploymentSecrets::compose` (key wraps from KMS or key files, then `DeploymentSigner::ensure`), and adapters for `SandboxSecrets` (the sandbox root CA at cell scope is written only when absent), `RunnerTokenSigner` (domain `nessa-sandbox-runner-token/v1`) and `ModelKeyWriter`. The wrap principal is the deployment id for the organization class and `local` for the cell class until cells are named. `crates/nessa-kms-aws` is the KMS `KeyWrap` (`Kms::new(config, credentials)`, `kms.key(class, key_id)`): Encrypt and Decrypt with `WrapContext::pairs()` as the encryption context and the key id pinned on Decrypt; an outage (5xx, throttling, no connection) is tried once more and is `Unavailable`, a refusal by policy or key state is `Refused`, a blob that does not open under this key and context is `Damaged`. `crates/nessa-aws` owns Signature Version 4 and the AWS keys (static or instance role).

# Agent core refactor: seams for parallel work

This page splits the refactor plan in
[agent-descriptors.md](agent-descriptors.md) into three seams that can be
built at the same time. Each seam owns a fixed set of files. The seams meet
only through the contracts below, which are already on the branch
`claude/project-thread-69hy7k`. All three seams start from the commit that
added this page.

```text
                 nessa-types::agents (descriptor, AgentId, launch)
                    ▲                ▲                     ▲
                    │                │                     │
  A wire ── agents.describe    B launch ── BindingRequest ──▶ C binding
  (protocol, desktop,          (composition, gateway         (nessa-sdk acp,
   client, scripts)             agents, launch, sandbox)      errors, models)
```

## Contracts (on the branch now)

### 1. Descriptor (`crates/nessa-types/src/agents/mod.rs`)

`AgentDescriptor` is plain data with one module per agent under `vendors/`.
Shared code reads facts from it and never names an agent. The fields are
`name`, `display_name`, `provider_name`, `needs_sign_in`, `account_kinds`,
`mock_command`, `credential`, `native_hooks`, `asks_before_every_tool`,
`asks_before_every_command` and `terminal_sign_in`.

A seam may add the fields it needs:

- Put each new field at the end of the struct.
- Give it a doc comment that states the fact.
- Set it in all four vendor files.

The lead resolves conflicts between seams that both add fields. Nobody
renames or removes an existing field.

### 2. Launch identity and the opening gate (`crates/nessa-types/src/agents/launch.rs`)

- `LaunchIdentity { agent: AgentId, account: AccountRef, model: Option<String> }`
  and `LaunchIdentity::default_of(agent)`.
- `AccountRef::{Default, Registered(String)}`. Every launch in this refactor
  uses `Default`.
- `LaunchSource::{Bundled, Installed, Managed, Mock}`. `Mock` starts the
  descriptor's `mock_command`, with no account and no credential.
- `OpeningPurpose::{Turn, WarmUp, StatusProbe, Delete}`,
  `trait OpeningGate { fn admit(&self, &LaunchIdentity, OpeningPurpose) -> Result<(), OpeningRefusal> }`
  and `AdmitAll`. Seam B calls the gate before every process start. Here the
  gate is always `AdmitAll`; the accounts work swaps in the real one.

### 3. Binding (`crates/nessa-sdk/src/infrastructure/acp/vendors/mod.rs`)

- `BindingRequest { config, model, limits, audit, prompt: Option<SystemPrompt>, approval_mode, native_hooks, state_directory }`.
  It is `Clone`, so a credential wrapper can bind again for each launch.
  `state_directory` is `<gateway directory>/<agent name>`, and composition
  creates it.
- `bind(agent, request) -> Result<Bound, AgentError>`, where
  `Bound { provider, deleter, sandbox }`.
- `approval_modes(agent, model_id) -> &'static [ApprovalModeChoice]`.

Seam C owns everything behind these three items. Seam B calls only these
three items. Changing any of their signatures needs the lead.

### 4. Wire: `agents.describe` (seam A defines it in `protocol/product/v1.json`)

```json
{ "agents": [ {
  "name": "claude", "displayName": "Claude",
  "needsSignIn": true,
  "accountKinds": ["default", "folder", "apiKey"],
  "credential": "kept",
  "nativeHooks": true,
  "hasMock": true,
  "terminalSignIn": "claude auth login"
} ] }
```

- Agents are listed in descriptor order.
- The gateway builds the answer from `nessa_types::agents::all()` and from
  nothing else.
- The desktop and `@nessa/client` read agent facts only from this answer.
- The `nativeHooks` catalog value is already a map from agent name to
  `"on"`/`"off"` (`product/state.rs`). Seam A makes the schema say so.

## Seams

### A. Wire

The plan's `schema` commit.

**Owns:**

- `protocol/**` and the generated `crates/nessa-protocol/src/product/**`
- in `crates/nessa-gateway/src/product/`: the `agents.describe` handler and its manifest entry only
- `src/desktop/**` and `packages/client/**`
- `scripts/dev-agent-config.mjs`
- `verification/desktop/scripts/e2e-agent.mjs`
- one stress step under `verification/desktop/scripts/stress-steps/`

**Does:**

- Adds `agents.describe`.
- Adds a Rust test that fails when the schema's agent enum, usage-limit
  provider, permission sources, `agent-credentials.json` accounts or
  `mcp-clients.json` keys disagree with the descriptor list.
- Removes the desktop and client unions, records and name checks named in
  the plan line.
- Adds a stress step that calls `agents.describe` and checks it against what
  the app shows.

### B. Launch

The plan's `launch` commit, plus the identity leftovers that are launch or
sign-in.

**Owns:**

- `crates/nessa-server/src/composition/**`
- `crates/nessa-gateway/src/agents/**`
- `crates/nessa-agent-launch/**`
- `crates/nessa-sandbox-runner/**` and `crates/nessa-sandbox/**`
- `crates/nessa-gateway/src/sandbox_runner/**`
- the src-tauri service definition

**Does:**

- One provider builder from `LaunchIdentity`, which calls `bind` and calls
  the gate.
- A credential wrapper for any `Credential::Kept` agent, replacing
  `CredentialedClaudeProvider`.
- Status probes through the builder.
- `LaunchSource::Mock`.
- Changes these to read the descriptor:
  - the launch pieces the plan names: `inherited_environment`,
    `credential_names`, `catalog_provider`, `validate_keyed_policy`,
    `bundled_launch`, `default_model`, `installed_launch`,
    `managed_adapter`, keyed profiles
  - `current_agent.rs` and `local_auth.rs` approval modes, which become
    `approval_modes(agent, model)`
  - the `{Claude, Codex}` deferred warm-up set, which becomes a descriptor fact
  - the identity leftovers:
    - `lease::login_variables` and the `sk-ant-api` check
    - the `local.rs` sign-in sources, `agent == Claude` and `codex_sign_in`
    - the `workspace.rs` `ClaudeSignIn` and `sk-ant-oat` checks
    - terminal program rules
    - the `sandbox_runner/runs.rs` and `lease.rs` agent checks
    - `EgressProvider` and `team_agent`

### C. Binding and errors

The plan's `binding` and `errors` commits, plus `ModelProvider`.

**Owns:**

- `crates/nessa-sdk/src/infrastructure/acp/**`
- `crates/nessa-sdk/src/application/agent_execution/agents/**`
- `crates/nessa-sdk/src/domain/model_metadata/**`
- the nessa-sdk tests for these

**Does:**

- One standard ACP binding, which branches only on capability values.
- A required `VendorWire` trait with no default methods, plus a named
  standard implementation for plain ACP agents.
- Deletes the four `binding.rs` skeletons.
- Error readers (`ErrorWire`, authentication, usage limits) become
  `VendorWire` methods.
- `ModelProvider` loses its agent-named variants.
- Keeps the shapes of `bind`, `BindingRequest`, `Bound` and `approval_modes`.

### Lead (`claude/project-thread-69hy7k`)

The lead:

- merges A, B and C
- writes the `fixture-agent` and `handle` commits: variant-less `AgentId`,
  plus the source checks AGENT-001 and AGENT-004 with negative controls
- writes the spec-test evidence
- runs the review rounds
- opens the one PR

## Rules for every seam

- Start from the contracts commit, and work on your own branch.
- Do not open a pull request. Push the branch and tell the lead. The lead
  merges every seam into the one refactor PR.
- Touch only the files your seam owns. If you need a change elsewhere, ask
  the lead.
- The goldens must not change:
  - `cargo test` of the golden tests (`verification/agents/golden/`)
  - `pnpm agents:golden` after
    `cargo build -p nessa-server -p nessa-mcp`
- Name each check after the rule it proves:
  `spec_agent_<n>_<scenario>`, `prop_agent_<n>_<...>` and
  `proof_agent_<n>_<...>`, for the requirement in
  [agent-descriptors.md](agent-descriptors.md).
- The pre-push check refuses new prose `//` comments. Doc comments are fine.
- Do not add compatibility shims.
- Keep stored spellings as they are.

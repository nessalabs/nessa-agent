# One descriptor per coding agent

## User intent

Saurav, 2026-12-07, after research on adding Google's Antigravity CLI
(`agy acp`): "find gaps on how easy it is to add a new ACP support, like how
the code is structured so that you can add these connectors easily and safely
and reliably", "it should be super easy to add a new ACP, and the code should
be structured so that we benefit from having this core, which is confirmed to
work well and supports all these different adapters. So adding a new ACP
should have been a piece of cake", and, not only sign-in, "throughout the
whole whatever the ACP touches and the core agent thing". He asked for the
refactor first as one pull request "as long as it matches current
description", and Antigravity as a second pull request on top. He also asked
whether Google supports several accounts, because several Claude and Codex
accounts per person are being planned in parallel
(thread "Support multiple Claude and Codex accounts"), and wants that taken
into account.

The goal: adding an agent is one descriptor, its vendor wire (only where its
ACP differs), recorded fixtures and a pin; the four agents Nessa runs today
(Claude, Codex, OpenCode, Kiro) behave exactly as they do now. The one-PR
shape is a delivery constraint; the commits inside it follow the steps below,
and the first commit captures today's behaviour so every later commit can be
checked against it.

Evidence for the gaps (main 57e7fe0): adding Kiro (#1618) changed 68 files and
needed three fixes after merge (#1619, #1631, #1623). Agents are named in five
identity enums (`AgentId`, `CredentialAgent`, src-tauri `Provider`, the desktop
`AgentId` union, product schema enum), in partial enums (`NativeHooksAgent`,
`LaunchAgent`, `ToolSource`, `UsageLimitProvider`, `ErrorWire`), in grouped
match arms (`AgentId::Opencode | AgentId::Kiro`) and in string lists and name
checks across gateway, desktop and harness. `AcpProfile` has 24 methods with
defaults and `AgentProvider` 9; OpenCode overrides none of `AcpProfile`'s.
Plan document: https://claude.ai/artifact/52s5tzDggLM36oSK24bM1B. Antigravity
research: https://claude.ai/artifact/9RwhXDjm6sZwLshzQg5fPf.

### Several Google accounts (finding)

Checked read-only on Saurav's Mac with agy 1.5.25: the Google login is one
keychain item (service `gemini`, account `antigravity`) and no flag or variable
picks a login profile; on macOS a separate `HOME` isolates it (the keychain is
found through `HOME`, and under an empty `HOME` `session/new` answers
Authentication required); where a new login is saved without a keychain is
not yet known. Per-process alternatives are `GEMINI_API_KEY` and
`AGY_ADC_AUTH` with `GOOGLE_APPLICATION_CREDENTIALS`. Swapping the keychain
item would handle Google's tokens outside agy, which Google's terms forbid. So
Antigravity's account kinds are the Mac user's Google login, an API key and a
cloud project; a `HOME` per Google login is later and unproven. This PR only
gives each descriptor its account kinds and the launch builder its account
parameter (the default account); the accounts work owns everything else.

## Requirements

Refactor pull request (no behaviour change):

- **AGENT-001**: Shared code cannot branch on which agent it runs. `AgentId` has no variants (it is a handle into the descriptor list), so no shared `match` can name an agent. The lists of agents are the descriptor list, the vendor registries (`nessa-sdk` pairs each descriptor with one `VendorWire`, the gateway pairs each with one gateway vendor part, and `nessa-agent-launch` pairs each sandbox-capable descriptor with one sandbox launch kind; each registry is matched to the descriptors both ways by a test). Vendor code is any file under a `vendors/` folder (`crates/nessa-types/src/agents/vendors/`, `crates/nessa-acp/src/vendors/`, `crates/nessa-gateway-machines/src/agents/infrastructure/vendors/`, `crates/nessa-agent-launch/src/vendors/`, `src/agents/vendors/`, each with one folder or file per agent and a `mod.rs` that is the list or registry); nothing outside a `vendors/` folder imports a single agent's module, only the list or registry. Shared code is every other `.rs`, `.ts`, `.tsx`, `.js` and `.mjs` file under `crates/`, `src/`, `src-tauri/src/` and `packages/`, except `#[cfg(test)]` modules, `tests/` folders and `tests.rs` files, `examples/`, `*.test.*`, generated code (`generated.rs`, `generated.ts`, `generated/`, which a test pins to the descriptors instead) and fixture data (`fixture/`, `fixtures/`, `in-memory/`, `preview.tsx`, `testing.ts`). `verification/` and `scripts/` are harness and tooling that drive real agents by name, and stay out. The check is `scripts/check-agent-sources.mjs` (`pnpm agents:sources --strict`). A stored spelling AGENT-003 (e) keeps may stay where it is read, listed line by line in `scripts/agent-sources-allowed.json` with its reason, and a test fails an allowance that no longer matches its line. In shared code a source check refuses every string value unique to one descriptor (its name, display name, provider name, binary, commands, variable names, key prefixes), each value split into tokens on case changes, `_`, `-`, `.`, `/` and `::` and matched case-insensitively as the same run of whole tokens (so `ANTHROPIC_API_KEY` is the run `anthropic api key`, and `api` or `anthropic` alone do not match); and any type, variant, field, constant, function, variable or module path whose tokens contain an agent's name. Model providers (`anthropic`, `openai`, the egress providers) and the variables in a provider's own namespace (`AWS_*`, which any agent on Bedrock reads) are not agent identity and are out of this rule. A planted agent name and a planted credential variable in shared code each make the check fail (negative controls).
  Required scenarios: shared-code-clean, planted-literal-fails, planted-variable-fails, registries-match-descriptors
- **AGENT-002**: An agent no build compiles, whose names, program and provider differ from every compiled agent, is listed by the gateway from catalog data alone, described, enabled, launched, and completes a turn; no build feature or descriptor of its own is needed (P2b: the test catalog's `quokka` entry, kind `standard-acp`, replaced the compiled fixture descriptor and its `fixture-agent` cargo feature). Folder and API-key account launches, which the fixture used to carry, are checked on Claude against the scripted ACP agent (`a_launch_on_a_folder_account_runs_in_that_accounts_folder`, `a_launch_on_a_key_account_is_handed_its_own_key_read_at_each_start` in `crates/nessa-server/tests/conversation/launch_configuration.rs`, run by eval story `aacct-folder-and-key-launch-isolation`).
  Required scenarios: registry-standard-agent-runs
- **AGENT-003**: Claude, Codex, OpenCode and Kiro behave as before. Golden files are captured before the refactor and every later commit keeps them byte-identical: (a) at the agent process boundary (`verification/agents/golden-capture.mjs`), every process the gateway starts for each agent logs its argv, its environment (secrets withheld, paths and ids normalised) and every ACP frame, grouped by the opening path that caused it: warm-up at start, first turn, a turn after each model (first two the gateway lists) and each approval preset it lists for that model, fork, resume after a restart, and delete (the eraser); the combinations walked and whether the gateway applied or refused each change are part of the golden, so dropping one changes it; (b) the gateway-to-runner launch spec (`SessionSettings` and the sandbox launch spec); (c) `agents.list`, setup readiness and sign-in card payloads on the product socket; (d) the error classification of every recorded error frame (sign-in needed, limit kind and reset, or a plain failure); (e) stored spellings: conversation agent names, saved usage-limit providers, sandbox native store, permission rule sources, credential accounts. The conversation stress plan from main also passes against the refactored build; it covers the sandbox placement (`sandboxTurn`, `sandboxMcp`), scheduled delivery and reads, which the product socket cannot drive into a fresh golden gateway.
  Required scenarios: golden-unchanged, stress-unchanged
- **AGENT-004**: A descriptor states every fact explicitly: descriptors cannot be built with `Default` or `..` struct update (a source check over `nessa-types::agents`, with a planted `..` as negative control), and each security capability (Drive policy sees every tool call, asks before every command, sandbox egress, hook suppression) must be given. A test enumerates every capability value and requires each to be used by at least one real agent, so a capability set for one agent only is a visible single-use value that review must accept, not a hidden name check.
  Required scenarios: no-struct-update, planted-struct-update-fails, every-value-used
- **AGENT-005** [property]: For every agent and account kind, the launch environment is the shared variables, the descriptor's inherited variables and the account's variables only, and never carries another agent's credential variable.
- **AGENT-006**: Every path that opens an agent session (first turn, resume, read, scheduled delivery, eraser, warm-up, sandbox lease) builds its provider from one launch identity (agent, account, model) through one builder. The sandbox lease is a placement of these paths, not a path of its own. The builder also reads the account's stored credential from the identity (today's `AgentCredentialSource::read(agent)`, for the default account), builds the environment for status probes (`managed_evidence`, `observe_keyed`, the readiness probe on `VendorWire`) from an identity, and calls one opening gate with (identity, purpose) before each process starts and after it ends; this PR's gate does nothing. The builder is the only constructor of the provider type (its fields are private to the builder's module), and the scenario records the launch identity each path passed and checks that the golden (a) frames for that path follow from it alone.
  Required scenarios: every-opening-path
- **AGENT-007**: A test-only build with a rename map (feature `agent-rename-check`) applies a map to every string field of every real descriptor (name, display name, provider name, binary, commands, variable names, key prefixes); its golden capture, with the map applied back, equals the original. Renaming is a test of the code only, never a data migration: stored records keep today's names.
  Required scenarios: renamed-golden-equal
  As built: each descriptor string goes through `vendors::named`, which under the feature reads `vendors/renames.rs` (ROT13 of the original, so word and case structure stay; a string missing from the map does not compile). `verification/agents/golden.rs` maps keys and strings back before sorting, and in this build only masks 64-hex fingerprints, which hash the renamed spec. Stored spellings on the allowlist are not renamed. Where a descriptor string meets something outside the build (a program on the search path, a repository data file such as the model catalog, a fixed-key wire object), the code compares or writes `vendors::named_back` of it; outside the rename build that is the string itself. Run with `pnpm agents:renamed`; CI runs it beside `pnpm agents:golden`.
- **AGENT-008** [property]: Each recorded fixture names the harness version it was recorded from, and a pin that moves without re-recording fails a test. For a direct agent the pin is its catalog band: a band whose `maxTestedCliVersion` moves above every recording of that agent fails a test.
  Required scenarios: every-direct-agents-newest-tested-version-was-recorded
- AGENT-003 (d) owns the error classification; the `errors` commit is checked by it.

Antigravity pull request (new behaviour, planned with its own model there):

AGENT-020 (the agent) and AGENT-021 (usage limits per agent account) are owned by [antigravity.md](antigravity.md). The questions round 2 left open, which AGENT-021 must settle: one gateway sequence orders sends (no sandbox clocks); which window or model group a turn uses, and how an error that names none is keyed; whether "newest" or "unknown stays unknown" wins between two errors; ties between snapshots; the reset passing as a transition so exhaustion can end; and one owner for the reset time shared with the existing usage-limit auto-continue in `nessa-conversation/src/application/service/sending/scheduled_messages.rs`.

Sign-in evidence keeps its current owner and rules
(`gateway-agent-sign-in-evidence`); a probe that only finds a credential never
clears a refusal of the same credential version. Keying it by account belongs
to the accounts work.

## Plan

Each step is one commit in the refactor pull request, compiles, keeps the test
suite green and deletes what it replaces. No compatibility shims (alpha rule);
types change in place. The harness (scripted agent, stress steps) is not
changed in the same commit as the code it checks.

Placement: descriptors are plain data in `nessa-types::agents` (a leaf crate
with no dependencies, already holding `providers::*_ACP`), which `nessa-sdk`,
`nessa-agent-launch`, `nessa-agent-credentials`, `nessa-protocol`, the gateway
and src-tauri can all depend on without a cycle. Descriptor fields use types
defined there (capability values, catalog provider name as a string); approval
levels keep `ApprovalModeChoice` as their one authority, moved into
`nessa-types::agents` and re-exported where it is used today. `nessa-sdk` holds the one vendor registry that pairs each descriptor
with its `VendorWire`; composition reads both.

- [x] `golden` Capture today's behaviour (AGENT-003 (a) to (e)) as golden files with a test that compares them. Extends `acp-recorder.mjs` to record argv and environment and wires `local_sandbox_host` into `gateway-stack.mjs` for the sandbox axis. Reviewed on its own.
- [x] `vendors` Move today's per-agent code into the `vendors/` folders: `infrastructure/{claude,codex,opencode,kiro}_acp/` in `nessa-sdk`; `claude.rs`, `codex.rs` and `credentialed_claude.rs` in `nessa-gateway-machines/src/agents/infrastructure/` into `infrastructure/vendors/`; `claude()`/`codex()` and the launch kinds of `nessa-agent-launch/src/spec.rs`; with each crate's registry. Pure moves, golden unchanged.
- [x] `descriptor` `AgentDescriptor` in `nessa-types::agents`, one module per agent under its `vendors/` folder, with the `const` list in `vendors/mod.rs`; `AgentId`'s name, provider name and listing read the descriptor (its variants stay until `handle`).
- [x] `identity` (the launch and sign-in leftovers moved to seam B, `ErrorWire` and `ModelProvider` to seam C in [refactor-seams.md](refactor-seams.md)) Fold `CredentialAgent`, src-tauri `Provider`, `NativeHooksAgent`, `LaunchAgent`, `ToolSource`, `UsageLimitProvider` and `ErrorWire` into descriptor fields or `AgentId`, keeping stored spellings (sandbox `native_store`, permission rules). `ModelProvider` becomes a catalog provider name (no agent-named variants); `EgressProvider` stays the egress wire and the descriptor names which egress provider serves it. One sandbox egress field replaces `team_agent` and `LaunchAgent::named`. `SessionSettings` (the vendor launch settings that cross the runner wire) stays in `nessa-agent-launch` as sandbox launch kinds, named by a descriptor field rather than by agent identity; `SavedUsageLimitProvider` keeps its stored spelling. Permission rule sources, `drive_tools::checked_source`, `folder_grant_unkept`, `lease::login_variables` (and the `sk-ant-api` check), `local.rs` sign-in sources and its `agent == Claude` check, `local_team`, warm-up audit, terminal program rules, `workspace.rs` `ClaudeSignIn` and its `sk-ant-oat` check, sandbox runner `native_store` codex config file, `sandbox_runner/runs.rs` and `lease.rs` agent checks read the descriptor.
- [ ] `schema` The product schema agent enum and usage-limit and permission-source enums, `agent-credentials.json` accounts and `mcp-clients.json` keys checked against the descriptor list by a test (the schema stays the hand-written source of the wire; the test fails when it disagrees); `agents.describe` on the wire. The desktop and `@nessa/client` read it and lose their unions, records and name checks: `onboarding.ts`, `opening.ts` `FigureId`, `composer-options.ts`, `recovery.ts`, `usage-limit.ts`, `team-profiles.ts`, `conversation-validate.ts`, `conversation-api.ts`, default agent and model; marks keyed by an id the descriptor gives. `dev-agent-config.mjs` and `e2e-agent.mjs` read the descriptor list.
- [ ] `launch` One provider builder from a launch identity (agent, account = default, model); `ConversationAgentSource` takes it; `inherited_environment`, `credential_names`, `catalog_provider`, `validate_keyed_policy`, `bundled_launch`, `default_model`, `installed_launch`, `managed_adapter`, keyed profiles, provider construction and the Tauri service definition (macOS and the Linux unit, which today persist and check only `CLAUDE_CONFIG_DIR`) read the descriptor.
- [ ] `binding` One standard ACP binding built from the descriptor, branching only on capability values; agent behaviour behind one required `VendorWire` trait with no default methods (per session, and also `approval_modes(model)`, the readiness probe such as today's Codex `sign_in_status`, and whether warm-up is deferred, which replace `current_agent.rs` approval modes, `local.rs` `codex_sign_in` and the `{Claude, Codex}` deferred set in `local_auth.rs`), plus a named standard implementation for agents whose wire is plain ACP. The four `binding.rs` skeletons are deleted.
- [ ] `errors` Error readers become `VendorWire` methods; `authentication.rs` and `usage_limit.rs` keep only the shared ACP rules.
- [x] `fixture-agent` A test-only descriptor (AGENT-002) and the rename build (AGENT-007). P2b (2026-12-11) deleted the descriptor and its feature: AGENT-002 is now held by the catalog entry `quokka`, and the review notes below that argue from the fixture describe the design as it was.
- [ ] `handle` `AgentId` becomes a handle into the descriptor list (no variants), keeping today's spellings on the wire and on disk; `nessa-protocol::agents` re-exports it; tests name agents through vendor constants. Source checks for AGENT-001 and AGENT-004, with their negative controls.

Seam with the accounts work (agreed with it on 2026-12-07): account kinds
are listed only on the descriptor (`default`, `folder`, `apiKey`); the
builder takes the account and reads its credential; status probes go through
the builder; the opening gate is where the accounts registry will admit,
lease and record each process.

Scope: the places a new agent would otherwise have to touch or would silently
miss (the inventory's hand-kept lists, grouped arms, name checks and partial
enums), plus every `AgentId::<Agent>` use, which becomes a descriptor read or,
in tests, a descriptor constant. Tests that mention an agent as data, and
model-provider code (egress, catalog providers), stay as they are. Expected
size: about 200 to 320 files, most of them mechanical `AgentId` call sites,
with the TypeScript shared code included.
`agents.describe` is a new, additive read method on the wire.

Recordings: the scripted agent already plays all four agents; real recordings
exist for Claude and Codex. OpenCode and Kiro are covered by the golden capture
and the stress plan in this PR.

## Adversarial review

Round 1 (fresh reviewer, plan only, 2026-12-07): BLOCK. Findings and
dispositions:

- The first AGENT-008 ("keep only the newest evidence") let a later
  credential-present probe clear a sign-in refusal of an unchanged, expired
  credential, breaking `RefusedUnchangedMeansNeeds`. Removed: sign-in evidence
  keeps its owner and rules; per-account keying moves to the accounts work.
- The first AGENT-009 had four counterexamples (a stale snapshot clearing a
  newer error, an unknown reset becoming known, two windows collapsing into
  one, exhaustion with no way out for agents without snapshots). Restated as
  AGENT-021 per (account, window), ordered by send time, tie to exhausted,
  success clears; moved to the Antigravity PR. A negative control ordering by
  delivery instead of send time breaks it.
- `limits`, `auth/status` evidence and per-account keying are new behaviour,
  so they left the refactor PR.
- Checks a refactor could game: `..CLAUDE` struct update copying Claude's
  facts into a new agent (now refused by AGENT-004's lint), a capability value
  equal to one agent's (now AGENT-001 forbids fields or variants named after
  agents), unbounded vendor modules (now one trait with no defaults). Added
  the renaming test AGENT-007, pin-bound fixtures AGENT-008 and the golden
  capture as the first commit.
- Missed places added to `identity`, `schema` and `launch`.
- No new crate: `nessa-protocol::agents` already owns identity and names.
  `ModelProvider` stays a model-serving provider, not an agent identity.
- OpenCode and Kiro have no recordings; scoped to golden parity.
- The Google accounts finding added.

Round 2 (fresh reviewer, 2026-12-07): BLOCK. Dispositions:

- Crate cycles (protocol depends on agent-launch; sdk types in a protocol descriptor): descriptors move to the leaf `nessa-types`, with their own value types; the vendor registry lives in sdk.
- `AgentId` with agent-named variants contradicts AGENT-001: it becomes a handle; `ModelProvider` loses its agent-named variants; stored spellings are kept and said so.
- AGENT-002's "every value differs" was impossible for flags: restated to names and commands, plus a capability combination no real agent has, plus AGENT-004's each-value-used check.
- AGENT-001's check was unspecified: now names what it reads, where its words come from, its exclusions, its scope and its negative control; it is a test, not a `[property]`.
- Unnamed places (client validators, usage-limit and team-profile models, `FigureId`, the Linux unit check, `EgressProvider`) added to `identity`, `schema` and `launch`.
- AGENT-021 had five more counterexamples and an unnamed owner: it is now only a list of what the Antigravity PR's model must settle.
- AGENT-007's "apart from the names" was a judgement call: now a rename build whose mapped golden capture must be equal; test-only, never a migration.
- The golden capture's axes now include opening path and normalised environment values, and it is taken at the process boundary so deleting internal functions cannot rewrite it.

Round 3 (fresh reviewer, 2026-12-07): BLOCK. Its three findings had one
cause, so the plan changed structure instead of patching again:

- What kept producing findings: AGENT-001 tried to prove "adding an agent is
  easy" by banning every word tied to an agent across the codebase. That word
  list caught generic values (`node`, `XDG_*`), model-provider code
  (`anthropic`, `openai`, egress) and hundreds of tests, so it needed a growing
  exclusion list and pushed the scope to 250 to 450 files, while still not
  proving the goal.
- Structural change: the goal is proved by behaviour, not by text. An
  `AgentId` without variants makes branching on an agent impossible to
  compile; the fixture agent (AGENT-002) and the rename build (AGENT-007) show
  nothing else is needed; the source check keeps only the values unique to one
  agent, whole-token, and leaves model providers and test data alone.
- The golden capture gained the runner launch spec, product socket payloads
  and stored spellings (B3), so "no behaviour change" has no unchecked wire.
- AGENT-004 now requires each capability value to be used by a real agent.

Round 4 (fresh reviewer, 2026-12-07): PASS WITH FIXES. The structure held;
fixes applied:

- F1: shared code is now named by paths; the sandbox launch kinds are a third,
  named list kept in step with the descriptors by a test; their wire tags stay
  in `spec.rs`, which is vendor code for this rule.
- F2: the golden capture enumerates today's supported combinations and makes
  that list part of the golden.
- F3: the source check and the rename build cover every string a descriptor
  owns (variables, commands, binary, key prefixes), and the fixture agent's
  sign-in command and service variables are checked.
- F4: registry and descriptors are matched both ways; approval modes, the
  readiness probe and deferred warm-up move onto `VendorWire`; AGENT-001 also
  refuses constants and module paths named after an agent.
- Advisory: AGENT-004 is a checked rule with scenarios, AGENT-010 folded into
  AGENT-003 (d), `ApprovalModeChoice` named as the authority, AGENT-006 says
  what its scenario observes and treats the sandbox lease as a placement.

Round 5 (fresh reviewer, 2026-12-07): PASS WITH FIXES. All three findings
were about where agent code may live: the lists, the registries and today's
vendor folders (`*_acp/`, gateway `claude.rs`, `codex.rs`,
`credentialed_claude.rs`) had no allowed home. Fixed with one rule (vendor
code = a `vendors/` folder per crate, reached only through its registry), a
`vendors` move commit, multi-token values matched as one run of tokens,
`examples/` and `verification/` named, and the extra places added to
`identity`. This is the last review round the rules allow before code.

Build decision (2026-12-07, lead): the first strict run of the source check
counted 4,576 values, two thirds of them in `scripts/` (the scripted agent,
pin and smoke tools, state-doc probes), which drive real agents by name the
way `verification/` does. `scripts/` moved out of shared code with
`verification/`; generated wire code (pinned by a schema test), in-memory
sample data and preview fixtures are fixture data. `src/agents/vendors/` is
the desktop's vendor folder.

## Verification

Pending.

# Eval suite census: old places

Read at nessa-agent ea562d80 (2026-12-07). Part of the [evaluation suite](../eval-suite.md) contract. The lists use only the four suite areas (`turns`, `enterprise`, `issues`, `desktop`) and the phases `A1` to `A4` and `final`; the names of these come from [`verification/eval/src/layout.ts`](../../../verification/eval/src/layout.ts).

Saurav's rule: every e2e-like test ends up under `verification/eval/`, and the old places are deleted. The machine-readable lists are one per area, `verification/eval/<area>/old-places.json` ([turns](../../../verification/eval/turns/old-places.json), [enterprise](../../../verification/eval/enterprise/old-places.json), [issues](../../../verification/eval/issues/old-places.json), [desktop](../../../verification/eval/desktop/old-places.json)), and one for shared pieces, [`verification/eval/census/old-places.json`](../../../verification/eval/census/old-places.json): one entry per old file, with its kind, its area, what replaces it and who deletes it. Only the open PR evidence store `verification/desktop/evidence/**` and the bridge `verification/eval/legacy/**` are listed as folders; every other folder is listed file by file. Product test fixtures and design evidence are not old places and take new files: `verification/agents/golden/`, `verification/agents/recordings/` and `verification/agents/golden.rs` (Rust unit tests read them through `golden.rs`, and `scripts/mcp-test-server/scripted-frames.mjs` reads the recordings), and `verification/hook-behavior/evidence/` (linked from `docs/design/agent_execution/hook-capabilities.md`). `scripts/architecture/eval-old-places.mjs` holds the lists to the tree: a new file in an old place fails, an entry missing from the lists at the base branch's tip fails (in CI the pull request's merge commit is compared with the fetched base; a local branch behind `origin/main` merges main first), and so does a listed file that no longer exists, so the lists shrink with every deletion until they are empty; an entry that leaves an area's list since the base tip needs a receipt in that area's `replaced.json` ([deletion receipts](../eval-suite.md#deletion-receipts)). One reference check reads every text file git tracks or would track (untracked files that are not ignored count too) except records (Markdown, anything under `docs/`, logs and evidence folders), binaries, `node_modules/`, `target/` and the lists themselves, and finds every old place a file names: by an import, a side-effect or dynamic import, a `new URL(…, import.meta.url)`, a repo-relative path string such as `"verification/desktop/scripts/smoke.mjs"`, a `"./x"` or `"../x"` string resolved against the file's folder, an HTML `src` or `href`, or a Rust string joined after `env!("CARGO_MANIFEST_DIR")` (directly, through a variable that holds such a path, or in `concat!`), resolved against the crate's folder; a resolved path counts only when it is a file, a listed place, or a folder holding listed places, and a folder names every listed place under it (a `./` or `../` string resolving to the file's own folder or one above it, and a Rust path a later join extends, name no folder). Comments are not read: JavaScript and TypeScript comments, Rust `//`, `///`, `//!` and `/* */`, HTML `<!-- -->`, and `#` lines in YAML, shell, Python and TOML. Each `package.json` script is read as a pointer, named `package.json#scripts.<name>`. A listed file may name an old place of its own phase or a `final` one; a file on no list (product code, other scripts and their tests) may name only `final` ones, and the eval engine (`verification/eval/src/`) imports none, whatever its phase. Pointers are the exception: workflows, `package.json` scripts, `scripts/source-comments.mjs`, `.gitattributes`, `eslint.config.js`, the `justfile` and `tsconfig.json` (`POINTER_FILES`) only list paths, so they may name an old place of any phase, never count as importers, and fail when they name a file or folder that no longer exists; the area pull request that deletes a file edits their lines too. Code that names a folder only to walk, copy or prefix-match what is in it, and copes with files disappearing, is listed in `FOLDER_POINTERS` with that folder, which then counts as a pointer and fails only once the folder is gone: `src/desktop/styles.test.ts` and `verification/desktop/scripts/scripted-e2e.mjs` (`verification/desktop/scripts`), `scripts/check-desktop.mjs` and `scripts/cloud/startup.test.mjs` (`scripts/desktop`), `verification/desktop/scripts/lib/server-cache.test.mjs` (its own folder), `verification/eval/src/layout.ts` (the runner, stress-step and chaos-action folders), and the check itself and its test. Anything else is moved to the census list as `final`, keeping its area, so no area pull request deletes a file that something it does not delete still names. Which files name an old place is derived from the tree on every run and never stored: an entry with an `importers` field fails, so an area pull request that deletes a file naming a `final` place edits only its own list. A workflow may name only old scripts that exist and are listed, `--only` stress kinds that some `legacy.json` lists, and stress numbers that the stress plan or a listed step takes, and a `pnpm <script>` in a workflow is read as that script's command; the stress runners are the two in `layout.ts` and every `package.json` script that runs one. Every old check a workflow runs (with `node`, `tsx`, `python`, `bash`, `sh` or `swift`, directly or through a `pnpm` script), every check in the scripted runner's (`scripted-e2e.mjs`) `checks` list when a workflow runs it, and every chaos runner it starts must be in some `legacy.json`; the same scanner holds this, so there is one reader of workflows. An area pull request therefore deletes the workflow lines that pass its step names. `verification/desktop/scripts/run-all.mjs` reads the checks it runs, and their order, from the `runAll` field of each `legacy.json`, so an area that deletes a check and its `legacy.json` entry leaves run-all consistent.

`scripts/workspaces/` holds two opt-in checks against a real Boat account, `boat-e2e.mjs` (cloud box VMs) and `boat-sign-in-live.mjs` (sign in with Boat), with the three helpers and their tests only `boat-e2e.mjs` uses. They are desktop (`A4`, cloud box) old places, guarded by name prefix (`MIXED_DIRECTORIES`), and are in no `legacy.json` because they need a person's account and run only by hand; the folder's other files test the headless-gateway guides and are not old places.

**Who deletes what.** `A1` to `A4` are the area threads (turns, enterprise, issues, desktop); each deletes the entries in its own list in the pull request that moves them in, and no area pull request edits another area's list. `final` entries, all in the census list, are shared pieces (the runners, `scenarios/stress.mjs`, `stress-shared.mjs`, `selectors.mjs`, the scripted agent, the bridge in `verification/eval/legacy/`, and files that something outside their own area's list still names): the pull request that empties the last area list deletes them too, and the architecture check fails while every area list is empty and a `final` entry or the bridge remains. Until then the bridge stays even when every `legacy.json` is empty; once the bridge is gone, every `legacy.json` must be empty.

| Area | Deleted by its area (own list) | Deleted in `final` (census list) | Total |
|---|---:|---:|---:|
| turns | 97 | 28 | 125 |
| enterprise | 131 | 18 | 149 |
| issues | 16 | 2 | 18 |
| desktop | 373 | 55 | 428 |
| core | 0 | 114 | 114 |
| **all** | **617** | **217** | **834** |

| Kind | Files |
|---|---:|
| fixture | 245 |
| step | 196 |
| helper | 124 |
| check | 109 |
| unit-test-of-harness | 105 |
| fake | 22 |
| runner | 20 |
| starter | 9 |
| stand-in | 4 |

### CI jobs and workflow entries that run old places

| file:line | job | runs |
|---|---|---|
| .github/workflows/local-auth.yml:372 | conversation-stress (sharded) | job header |
| .github/workflows/local-auth.yml:421 | conversation-stress | `node --test vds/lib/hover-state.test.mjs` |
| .github/workflows/local-auth.yml:451 | conversation-stress | `verification/host-service/host-service.mjs` |
| .github/workflows/local-auth.yml:460 | conversation-stress | `verification/host-service/remote-host.mjs` |
| .github/workflows/local-auth.yml:484 | conversation-stress | `pnpm test:e2e:stress` (sharded) |
| .github/workflows/local-auth.yml:497-500 | conversation-stress | Codex/OpenCode `providerConversation` via `test:e2e:stress --only`; reads KNOBS from `vds/lib/stress-plan.mjs` |
| .github/workflows/local-auth.yml:503-516 | conversation-stress | sandbox isolation steps as root (`conversation-stress.mjs --sandboxEgresses 1 --teammat...`) |
| .github/workflows/local-auth.yml:531 | conversation-checks | job header |
| .github/workflows/local-auth.yml:614 | conversation-checks | `pnpm agents:golden` (verification/agents/golden-capture.mjs) |
| .github/workflows/local-auth.yml:627 | conversation-checks | `pnpm test:e2e:scripted` |
| .github/workflows/local-auth.yml:629 | conversation-checks | `vds/github-live-events.mjs` |
| .github/workflows/local-auth.yml:631 | conversation-checks | `vds/usage-limit.mjs` |
| .github/workflows/local-auth.yml:633 | conversation-checks | `vds/chat-details.mjs` |
| .github/workflows/local-auth.yml:635 | conversation-checks | `vds/style-writer.mjs` |
| .github/workflows/local-auth.yml:637 | conversation-checks | `vds/drag.mjs --only resize-mid-drag,return-interrupted` |
| .github/workflows/local-auth.yml:645-647 | conversation-checks | webhook step in WebKit/Chromium (`conversation-stress.mjs --webhooks`) |
| .github/workflows/local-auth.yml:651-742 | conversation-checks | WebKit single-step runs: menuPanels, peer, menus, asks, sidebarViews, pickers+appModes, composers+voices, githubs, channels, onboardings (each reads KNOBS from stress-plan.mjs) |
| .github/workflows/local-auth.yml:753 | conversation-checks | `pnpm test:e2e:chaos` |
| .github/workflows/local-auth.yml:1023 | local-auth (perf leg) | imports `vds/lib/browser.mjs` inline |
| .github/workflows/local-auth.yml:1033 | local-auth (perf leg) | `vds/perf-budget.mjs --mode prod` |
| .github/workflows/local-auth.yml:921,924,930 | linux-desktop | `pnpm desktop:smoke` (+ `--app-package`, `--app-host`) — scripts/desktop/native-window-smoke.mjs (AMBIGUOUS) |
| .github/workflows/local-auth.yml:1054 | local-auth | `node --test scripts/agents/*.test.mjs` (tooling tests; not moved) |
| .github/workflows/local-auth.yml:1195 | local-auth | `node --test scripts/conversation-smoke/*.test.mjs` |
| .github/workflows/local-auth.yml:1198 | local-auth | `scripts/smoke-conversation.mjs` |
| .github/workflows/local-auth.yml:1201 | local-auth | `scripts/smoke-windows-private-files.ts` |
| .github/workflows/local-auth.yml:1204 | local-auth | `scripts/smoke-auth.mjs` |
| .github/workflows/local-auth.yml:1211 | local-auth | `scripts/smoke-install-agent.mjs` |
| .github/workflows/local-auth.yml:346,354 | frontend | comment: mcp-test-server tests via `pnpm scripts:test`; `pnpm scripts:cloud:test` |
| .github/workflows/local-auth.yml:115-116,375,379,1409 | changes / required-checks | `stress`, `stress_shards` outputs and `conversation-stress` in required-checks needs |
| .github/workflows/conversation-stress-load.yml:77,171,179 | load | `pnpm test:e2e:stress` at load; `pnpm test:e2e:chaos` |
| .github/workflows/canonical-browser-verification.yml:22,58,65,71 | browsers | `vds/user-flow-ordering.mjs`, `vds/settings-action-owners.mjs`, `pnpm test:e2e:scripted` |
| .github/workflows/store-contract.yml:65-70 | store-contract | `vds/two-replica.mjs --only` the `pair` steps of `enterprise/legacy.json` |
| .github/workflows/store-contract.yml:73-77 | store-contract | `vds/enterprise-chaos.mjs --only` the `chaosActions` of `enterprise/legacy.json` |
| .github/workflows/gateway-scale.yml:41,72 | scale | `pnpm test:scale` (scripts/scale/gateway-scale.mjs) |
| .github/workflows/agent-launch.yml:20,46 | pinned-agents | `scripts/agent-launch/pinned-agents.test.mjs` (AMBIGUOUS) |
| .github/workflows/visual-review.yml:27 | review | `scripts/visual-review/check.mjs` (tooling; not moved) |
| justfile:224 | spec | `spec-test verify --specs verification/specs --tests verification` |
| justfile:229 | spec (native browser) | `spec-test verify --specs verification/specs/browser --tests verification/desktop/specs` |

### package.json scripts pointing at old places

| line | script | target |
|---|---|---|
| package.json:22 | `scripts:test` | `…scripts/mcp-test-server/*.test.mjs… (one glob of several)` |
| package.json:29 | `agents:golden` | `node verification/agents/golden-capture.mjs` |
| package.json:52 | `desktop:smoke` | `node scripts/desktop/native-window-smoke.mjs` |
| package.json:57 | `server:smoke` | `tsx scripts/smoke-connect.mjs` |
| package.json:72 | `agent:e2e` | `cargo build -p nessa-server && tsx scripts/e2e-agent.mjs` |
| package.json:73 | `auth:e2e` | `cargo build -p nessa-server && tsx scripts/smoke-auth.mjs` |
| package.json:74 | `install:e2e` | `cargo build -p nessa-server && tsx scripts/smoke-install-agent.mjs` |
| package.json:80 | `test:e2e:scripted` | `node verification/desktop/scripts/scripted-e2e.mjs` |
| package.json:81 | `test:e2e:stress` | `node verification/desktop/scripts/conversation-stress.mjs` |
| package.json:82 | `demo` | `cargo build -p nessa-server && node verification/desktop/scripts/demo.mjs` |
| package.json:83 | `test:e2e:chaos` | `node verification/desktop/scripts/conversation-chaos.mjs` |
| package.json:84 | `test:scale` | `node scripts/scale/gateway-scale.mjs` |
| package.json:85 | `verify:desktop` | `node verification/desktop/scripts/run-all.mjs` |
| package.json:86 | `check:layout-shift` | `node verification/desktop/scripts/layout-shift.mjs` |
| package.json:87 | `verify:desktop:test` | `node --test verification/desktop/scripts/lib/*.test.mjs` |
| package.json:88 | `verify:desktop:smoke` | `node verification/desktop/scripts/smoke.mjs` |
| package.json:89 | `verify:desktop:perf` | `node verification/desktop/scripts/perf-budget.mjs` |
| package.json:90 | `verify:desktop:alpha` | `node verification/desktop/scripts/alpha-perf.mjs` |
| package.json:91 | `verify:desktop:safe-area` | `node verification/desktop/scripts/safe-area.mjs` |
| package.json:92 | `verify:desktop:drag` | `node verification/desktop/scripts/drag.mjs` |
| package.json:93 | `verify:desktop:focus` | `node verification/desktop/scripts/focus.mjs` |
| package.json:94 | `verify:desktop:responsive` | `node verification/desktop/scripts/responsive.mjs` |

### Docs and skill text that tell people to add stress steps or use old places

Instructions (must be rewritten to point at verification/eval/):

| file:line | what it says |
|---|---|
| AGENTS.md:90-93 | Conversation stress: add a step to `pnpm test:e2e:stress` |
| CODING_STANDARDS.md:138-145 | Gate 19: a feature is flexed in the conversation stress check; add a step |
| CODING_STANDARDS.md:1256-1300 | "Conversation stress" section: `pnpm test:e2e:stress`, add `STRESS` phrase in `scripts/mcp-test-server/scenarios/stress.mjs` (1274), step file `vds/stress-steps/<kind>.mjs` (1276), `lib/stress-shared.mjs`/`stress-plan.mjs`/`stress-steps.mjs`/`stress-steps.test.mjs` (1281-1284), `NESSA_STRESS_ROUNDS` and the `conversation-stress` job (1294-1297) |
| CODING_STANDARDS.md:1304-1322 | chaos: `pnpm test:e2e:chaos`, add a kind in `vds/lib/chaos-plan.mjs` |
| CODING_STANDARDS.md "Old steps and chaos actions during the transition" | the stress-step and chaos-action how-to above, kept only while the [step gate](../eval-suite.md#two-rules-from-saurav) is open; the pull request that closes the gate deletes it |
| CODING_STANDARDS.md:1352 | feature-file evidence names a conversation stress step |
| CODING_STANDARDS.md:296,341 | visual coherence: `node vds/coherence.mjs`, `vds/lib/coherence.mjs` |
| CODING_STANDARDS.md:1175-1178,1200,1207,1246-1248 | browser verification: script under `verification/`, `verification/desktop/CHECKLIST.md`, `pnpm test:e2e:scripted`, `lib/browser.mjs`, `covers.mjs`, `lib/see-through.mjs` |
| .claude/skills/desktop-verification/SKILL.md:3,13,58-61,129,158,164 | runs `vds/smoke.mjs`, `safe-area.mjs`, `perf-budget.mjs`, `run-all.mjs`; port onto `lib/`; evidence under `verification/desktop/evidence/<check>/` |
| .claude/agents/visual-coherence-review.md:16 | `node vds/coherence.mjs --shots ...` |
| docs/design/logical-gateway/enterprise-contracts.md:47,1585,1599 | stress step names owned by phases; stubs have no `plan`; pair steps run by `two-replica.mjs` |
| docs/design/agent-accounts.md:488 | "Stress steps (one file each in `vds/stress-steps/`)" |
| docs/codebase-structure.md:91,1791 | stress runner background pause/drain location; qualification list |
| verification/README.md, verification/desktop/CHECKLIST.md, MANUAL-CI.md | harness docs (in Part 1) |

References (update links when files move): 37 pages under docs/state/ (62 lines) list old files in `sources:` front matter, e.g. docs/state/user-flow-coverage.md:20-21, services/desktop/workspace/transcript-follow.md:17, ssh-forward.md:28, gateway/sandbox-lifecycle.md:19-20, sandbox-ec2-key.md:23, sandbox-turn-defences.md:14,164, sandbox-boat-key.md:21, auth/auth-group-registry.md:18, tooling/demo-run.md:16, host/remote/remote-operation.md:22, sdk/save-takeover.md:17 (their `sourceRevision` checkpoints must advance per docs/state/authoring.md). 25 further docs/ pages outside docs/state and docs/reviews mention old paths or `test:e2e` (e.g. docs/design/conversation-handoffs.md:179, terminals.md:311-312, channels.md:115,186,334, voice-chat.md:257, github-connect.md:201, boat-sign-in.md:146, durable-sessions-resume.md:226,301, user-flow-ordering.md:66, external-events.md:126, enrolled-record-head-lab.md:243). docs/reviews/** (historical evidence) mention them ~100 more times; leave as history.


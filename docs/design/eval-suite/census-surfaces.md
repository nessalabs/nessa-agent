# Eval suite census: surfaces

Read at nessa-agent ea562d80 (2026-12-07). Part of the [evaluation suite](../eval-suite.md) contract. Areas named turns, enterprise, sharing, issues, apps, devices and window below map to the four suite folders: sharing goes to `enterprise/`; apps, devices and window go to `desktop/`.

## Surfaces

### 2a. Stress-step surfaces

One row per step (the step is the surface and today's coverage). `stub` = placeholder, so surface is **not covered**.

**turns** (49): `accessRequest`, `accountLaunch`, `agentAccounts`, `agentPlan`, `agentsDescribe`, `ask`, `await`, `background`, `changes`, `channel`, `close`, `coordinator`, `delegate`, `drift`, `fail`, `failedControl`, `fresh`, `handoff`, `large`, `long`, `mockAgents`, `model`, `notice`, `parent-stop`, `park`, `permission`, `provenance`, `providerConversation`, `question`, `raise`, `refused-access`, `reply`, `restart`, `retryRow`, `retrySpent`, `reviews`, `settledResubmit`, `signIn`, `signInRefusal`, `steer`, `stop`, `stream`, `style`, `switch`, `unsigned`, `usageLimit`, `waitingRow`, `watch`, `withdraw`

**enterprise** (54): `awsSetup`, `boatSignIn`, `budgetExhausted`, `costLimitHard` (stub), `costLimitLateUsage` (stub), `costLimitLowered` (stub), `egressBudget`, `egressFailover` (stub), `egressLedger` (stub), `egressTokenRefused` (stub), `enterpriseSmoke`, `hostedFailover` (pair), `hostedRestore` (pair), `hostedSignIn`, `leaderKill` (pair), `leaderKillMidSave` (pair), `leaderRelay` (pair), `leaderZombie` (pair), `modelAccountKeys`, `nativeRouting` (stub), `orgLink`, `orgOffers`, `orgRetire` (pair), `orgRouting` (stub), `payerFixed`, `publicOrigin`, `replicaDrain` (stub), `revocationDelay`, `rosterSignIn`, `routerStalePlacement` (stub), `sandboxAdopt` (pair), `sandboxBoat`, `sandboxCrash`, `sandboxEc2`, `sandboxEgress`, `sandboxHosted`, `sandboxHostedBoat` (pair), `sandboxLifecycle`, `sandboxLostWake`, `sandboxMcp`, `sandboxRootImport` (pair), `sandboxSleep`, `sandboxTurn`, `schemaRefusal` (pair), `secretsFailover` (pair), `teammatePlantsAgentConfig`, `telemetry`, `tenancyRace` (pair), `twoOrgAgents` (stub), `twoOrgIsolation` (pair), `twoOrgTelemetry` (stub), `usageReconcile`, `usageSummary`, `usageTab`

**sharing** (20): `connectorRefresh`, `groupAsk`, `groupChannel`, `groupDelete`, `groupRemoval`, `groupStoreOffline`, `groups`, `guestShare`, `issueShare`, `ownerTransferVsCreate` (stub), `peer`, `projectShare`, `resourceShare`, `resourceShareUse`, `sharedChat`, `teamChatProfile`, `teamConnectorsOnly`, `teamProfile`, `teammateReach`, `teams`

**issues** (10): `issue`, `issueAnswer`, `issueBoard`, `issueDelivery`, `issueOwner`, `issueSidebar`, `needsYou`, `projectChats`, `projectTabs`, `turnProgress`

**apps** (12): `appCredentials`, `appDesktop`, `apps`, `dynamicApps`, `github`, `huddle`, `largeApp`, `mcp`, `outsideKey`, `publish`, `teamGithubApp`, `webhook`

**devices** (16): `cloudbox`, `gatewayPairing`, `inputFiles`, `linking`, `namespaceLock`, `onboarding`, `pairedCatalogue`, `passphrase`, `projectPlace`, `remoteHost`, `restore`, `storeReset`, `touchId`, `tunnel`, `upgrade`, `webLogin`

**window** (30): `appMode`, `aside`, `attach`, `attachmentGcVsHold` (stub), `browserTab`, `chatDetails`, `composer`, `control`, `delete`, `launch`, `longChat`, `menu`, `menuPanel`, `panel`, `paste`, `picker`, `rename`, `resume`, `run`, `seeThrough`, `sidebarView`, `swipe`, `table`, `terminal`, `trace`, `transcriptView`, `voice`, `wideIndex`, `window`, `zoom`

### 2b. docs/state/user-flow-coverage.md journeys

| surface | source | area | covered today by (e2e-like) | out of scope by decision? |
|---|---|---|---|---|
| Observe startup | docs/state/user-flow-coverage.md:80 | devices | `launch` step; vds/gateway-states.mjs, onboarding-readiness.mjs | no ("native service effects remain separate") |
| Connect or recover (supervisor) | :81 | window | vds/gateway-window.mjs, `restart` step | no (WebKit/native-window acceptance unrun) |
| Retry terminal failure | :82 | window | vds/gateway-states.mjs | no (native-window acceptance unrun) |
| Renew browser access | :83 | devices | `webLogin`, `publicOrigin` steps | no (needs server E2E) |
| Sign out | :84 | devices | partial: `hostedSignIn` signs a hosted phone out (stress-steps/hostedSignIn.mjs:549); browser sign-out none | no |
| First send / unknown-receipt retry | :124 | turns | `settledResubmit`, `reply`, `fresh` | no |
| Read and reconnect | :125 | window | `restart`, `wideIndex`, vds/panel-list-follow.mjs | no |
| Queue/reorder/steer/remove | :126 | turns | `steer` | no |
| Stop active/queued work | :127 | turns | `stop`, `parent-stop`, vds/parent-stop.mjs | no |
| Answer review/question | :128 | turns | `permission`, `reviews`, `question`, `ask`, `waitingRow`, vds/question-pages.mjs | no |
| Switch/close/restore tabs | :129 | window | `close`, vds/local-tab-lifetimes.mjs | no |
| List/archive/delete | :130 | window | `delete`, `rename`, vds/session-rows.mjs | no |
| Pick/paste/drop | :140 | window | `attach`, `paste`, vds/attachments-races.mjs | no (native gestures unverified) |
| Upload and release previews | :141 | window | `inputFiles`, vds/user-attachments.mjs; `attachmentGcVsHold` is a stub | no |
| Split/move/close panes | :142 | window | vds/drag.mjs, focus.mjs, perf-budget.mjs, smoke.mjs | no |
| Pair/approve/revoke devices | :143 | devices | `linking`, `gatewayPairing`, `pairedCatalogue`, vds/linked-devices.mjs, gateway-pairing.mjs | no |
| Share/change/revoke conversation grants | :144 | sharing | `peer`, `sharedChat`, `resourceShare`, vds/share-dialog.mjs | no |
| Revoke remembered permission rules | :145 | turns | partial: vds/scripted-scenarios.mjs:258 stores a rule, vds/settings-page.mjs:366 shows the row; revoke: none | no |
| Manage stored MCP integrations | :146 | apps | `mcp`, vds/mcp-servers-gateway.mjs | no (live remote consent not established) |
| Configure native harness hooks | :147 | turns | verification/hook-behavior/* (live, not CI); fixture `native-hooks-on` | no (live harness startup unverified) |
| Enable waiting-review notifications | :148 | window | `notice`, vds/settings-page.mjs (review-notices lib) | no (real OS prompts unverified) |
| MCP Apps/reviews | :149 | apps | `apps`, `huddle`, vds/mcp-apps*.mjs, app-review.mjs | no |
| SDK attachment/scheduling/reviews/cleanup | :159 | turns | stress steps generally | **yes**: "New Rust coverage and dynamic provider execution not established here" (:157 "Explicit exclusion" column) |
| Gateway commands/deletion/resources | :160 | core | stress steps generally | **yes**: "No production accounts or live provider calls" (:160) |
| Pairing/retained reads/storage recovery | :161 | devices | `storeReset`, `upgrade`, `restore` | **yes**: "Existing links do not establish new cross-process fault coverage" (:161) |

### 2c. Cedar policies (20 files: 19 under crates/, 1 TypeScript-loaded in packages/github-webhooks)

Construction: **from_sources/from_policies** = a separate constructor takes the policy text as a string (new() calls it with the constant), so a test can feed other text; **const-in-new** = parses the include_str! constant inside new(); **static** = parsed into a LazyLock static.

| .cedar file | area | evaluator (file:line) | construction | policies | with @id | covered today by (by step topic; not checked per policy id) |
|---|---|---|---|---|---|---|
| crates/nessa-app-package/src/infrastructure/cedar/policies.cedar | apps | evaluator.rs:16 const, :27 new() → :31 `from_sources` (private) | from_sources | 3 | 3 | `appDesktop`, `apps`, `dynamicApps` |
| crates/nessa-auth-adapters/src/cedar/policies.cedar | sharing | evaluator.rs:20 const, :41 new() → :47 `from_sources` (private) | from_sources | 31 | 31 | `groups`, `teams`, `peer`, `gatewayPairing`, `orgOffers` |
| crates/nessa-auth-adapters/src/cedar/guest_bridge/policies.cedar | sharing | guest_bridge/mod.rs:10 const, :19 new() parses at :21 | const-in-new | 1 | 1 | `guestShare` |
| crates/nessa-auth-adapters/src/cedar/guest_call/policies.cedar | sharing | guest_call/mod.rs:10 const, :19 new() parses at :21 | const-in-new | 1 | 1 | `guestShare` |
| crates/nessa-auth-adapters/src/offer_policy/cedar/policy.cedar | enterprise | offer_policy/cedar/mod.rs:13 `static POLICY: LazyLock` parses at :17; new() :35 | static | 4 | 4 | `orgOffers`, `orgLink` |
| crates/nessa-backup/src/infrastructure/cedar/policies.cedar | devices | evaluator.rs:16 const, :41 new() → :45 **pub** `from_sources` | from_sources (pub) | 17 | 17 | partial: `restore` step (conversation-stress.mjs:533 runs `nessa-backup-restore prepare` before listen, knob `restores`) |
| crates/nessa-conversation-stores/.../access_policy/cedar/ownership.cedar | sharing | access_policy/cedar/evaluator.rs:28 (POLICIES array :28-32), :78 new() → :82 `from_sources` (private) | from_sources | 34 | 34 | `resourceShare`, `sharedChat`, `groupRemoval`, `teamProfile` |
| .../access_policy/cedar/shares.cedar | sharing | evaluator.rs:29 (same bundle) | from_sources | 13 | 13 | `resourceShare`, `projectShare`, `issueShare` |
| .../access_policy/cedar/readers.cedar | sharing | evaluator.rs:30 (same bundle) | from_sources | 9 | 9 | `sharedChat`, `resourceShareUse` |
| .../access_policy/cedar/profiles.cedar | sharing | evaluator.rs:31 (same bundle; also `profile_sources()` :61) | from_sources | 14 | 14 | `teamProfile`, `teamChatProfile`, `payerFixed` |
| .../access_policy/cedar/sandboxes.cedar | enterprise | evaluator.rs:32 (same bundle) | from_sources | 2 | 2 | `sandboxTurn`, `sandboxLifecycle` |
| crates/nessa-conversation-stores/.../directory_policy/cedar/policy.cedar | sharing | directory_policy/cedar/mod.rs:94 `static BASE: LazyLock` parses at :99 | static | 4 | 4 | `peer` (folderGrants.list/share/revoke) |
| crates/nessa-conversation-stores/.../owner_phone_policy/cedar/policies.cedar | devices | owner_phone_policy/cedar/evaluator.rs:14 const, :38 new() → :41 `from_sources` (private) | from_sources | 3 | 3 | `pairedCatalogue`, `inputFiles` |
| crates/nessa-conversation-stores/.../permission_rules/cedar/rules.cedar | turns | permission_rules/cedar/evaluator.rs:21 const, `fn load()` :33, `static BUNDLE: LazyLock` :63 | static | 3 | 3 | `permission`, `raise`, vds/scripted-scenarios.mjs:258 (remembered allow) |
| crates/nessa-conversation-stores/.../tool_policy/cedar/tools.cedar | turns | tool_policy/cedar/bundle.rs:13 `POLICY_FILES`, `load()` :31 → :35 `from_sources` (pub(super)) | from_sources | 5 | 5 | `peer` (tool rules), `provenance` |
| crates/nessa-conversation-stores/.../tool_policy/cedar/apps.cedar | apps | bundle.rs:13 (same bundle; app_evaluator.rs) | from_sources | 6 | 6 | `apps`, vds/mcp-apps-gateway.mjs |
| crates/nessa-conversation-stores/.../usage_limit_policy/cedar/policies.cedar | turns | usage_limit_policy/cedar/evaluator.rs:13 const, :24 new() parses at :26 | const-in-new | 4 | 4 | `usageLimit`, vds/usage-limit.mjs |
| crates/nessa-gateway-machines/src/agents/infrastructure/accounts/cedar/policies.cedar | turns | accounts/cedar/evaluator.rs:16 const, :30 new() parses at :32 | const-in-new | 4 | 4 | `agentAccounts`, `accountLaunch` |
| crates/nessa-issues/src/infrastructure/cedar/policies.cedar | issues | infrastructure/cedar/mod.rs:33 new() → :37 `from_policies` (private) | from_policies | 10 | 10 | `issue`, `issueShare`, `issueOwner` |
| packages/github-webhooks/src/relay/infrastructure/cedar/policies.cedar | apps | relay/infrastructure/cedar/evaluator.ts:8 `import policy`, module-level `policies` const :13, guard :24, class `CedarRelayPolicyEvaluator` :28 | module const (TS, cedar-wasm) | 1 | 1 | `webhook` step (relay is verified by Worker tests, per vds/github-live-events.mjs header) |

Totals: 20 files, 177 policies, 177 with `@id` (every policy carries one; counted as `^@id` lines vs `permit(`/`forbid(` lines). from_sources/from_policies: 12 files across 7 evaluators (only nessa-backup's is `pub`, tool_policy's `pub(super)`, the rest private); const-in-new: 4; static LazyLock: 3; TS module const: 1. The plan's count of 20 holds only when the TypeScript relay policy is included (19 under crates/).

### 2d. Protocol methods (protocol/product/manifest.json: 282 methods in 46 namespaces; protocol/manifest.json adds only `gateway.getHealth`)

`covered` = number of methods some e2e-like file calls directly (`"ns.method"` literal or `.ns.method(`); methods reached only through the window UI are not detected. `excl` = listed in protocol/product/surface-exclusions.json (38 entries; excluded from the agent-tool surface catalog, **not** an eval scope decision).

**turns**

| namespace | source | methods | covered | uncovered methods (no direct harness call) | covering files (sample) |
|---|---|---|---|---|---|
| agentAccount | protocol/product/manifest.json:379 | 4 | 0 | list, add, rename, setDefault |  |
| agents | protocol/product/manifest.json:403 | 9 | 7 | setNativeHooks, unsubscribe | s:mockAgents.mjs, lib/open-failure-evidence.mjs, s:agentsDescribe.mjs |
| changes | protocol/product/manifest.json:1408 | 4 | 2 | guide.read, guide.set | s:changes.mjs |
| channel | protocol/product/manifest.json:915 | 7 | 2 | setCoordinator, setHome, folderPack, folderRead, folderSeed | s:projectPlace.mjs, s:changes.mjs, s:cloudbox.mjs |
| conversation | protocol/product/manifest.json:173 | 49 | 35 | recordsHead, steer, receipt, questionReview, answerQuestion, catalogueHead, catalogueManifest, catalogueResolve, subscribeEvents*, readEarlier, peek, switchAgent, webhook.cursor, webhook.reset | conversation-chaos.mjs, s:appCredentials.mjs, share-dialog.mjs |
| replyStyle | protocol/product/manifest.json:975 | 2 | 2 | — | s:style.mjs |

**enterprise**

| namespace | source | methods | covered | uncovered methods (no direct harness call) | covering files (sample) |
|---|---|---|---|---|---|
| boat | protocol/product/manifest.json:1056 | 5 | 3 | save, cancelSignIn | s:boatSignIn.mjs, s:cloudbox.mjs, s:projectPlace.mjs |
| budget | protocol/product/manifest.json:1600 | 3 | 0 | list, set, remove |  |
| modelAccount | protocol/product/manifest.json:1630 | 3 | 0 | get, setKey, clearKey |  |
| modelUsage | protocol/product/manifest.json:1618 | 1 | 0 | list |  |
| org | protocol/product/manifest.json:1515 | 7 | 7 | — | s:guestShare.mjs, s:orgLink.mjs, s:orgOffers.mjs |
| usage | protocol/product/manifest.json:1624 | 1 | 1 | — | s:usageReconcile.mjs, s:usageSummary.mjs, s:usageTab.mjs |

**sharing**

| namespace | source | methods | covered | uncovered methods (no direct harness call) | covering files (sample) |
|---|---|---|---|---|---|
| connector | protocol/product/manifest.json:1678 | 5 | 1 | list, remove, authorize, revoke | s:teamGithubApp.mjs |
| directory | protocol/product/manifest.json:861 | 3 | 3 | — | s:peer.mjs |
| grants | protocol/product/manifest.json:805 | 3 | 0 | subscribe*, page*, unsubscribe* |  |
| group | protocol/product/manifest.json:71 | 8 | 0 | list, members, create, rename, move, delete, addMember, removeMember |  |
| guest | protocol/product/manifest.json:1575 | 4 | 2 | refresh, hangUp | s:guestShare.mjs |
| owner | protocol/product/manifest.json:921 | 3 | 0 | transfer, choices, people |  |
| peer | protocol/product/manifest.json:751 | 5 | 4 | relay | lib/grant-chat.mjs, gateway-pairing.mjs, s:sharedChat.mjs |
| person | protocol/product/manifest.json:89 | 8 | 0 | rename, membership, invite, invites, withdrawInvite, remove, restore, setRole |  |
| profile | protocol/product/manifest.json:1648 | 5 | 0 | list, save, remove, attachConnector, detachConnector |  |
| share | protocol/product/manifest.json:1477 | 9 | 0 | grant, revoke, list, received, chats, candidates, offer, offerRevoke, offers |  |

**issues**

| namespace | source | methods | covered | uncovered methods (no direct harness call) | covering files (sample) |
|---|---|---|---|---|---|
| issue | protocol/product/manifest.json:1344 | 17 | 12 | update, setStatus, linkExternal, setSource, page* | s:issue.mjs, s:github.mjs, s:issueDelivery.mjs |

**apps**

| namespace | source | methods | covered | uncovered methods (no direct harness call) | covering files (sample) |
|---|---|---|---|---|---|
| apps | protocol/product/manifest.json:553 | 14 | 10 | untrust, transferBegin*, transferWrite*, transferRead* | s:appCredentials.mjs, s:appDesktop.mjs, s:apps.mjs |
| artifact | protocol/product/manifest.json:354 | 2 | 1 | unpublish | verification/desktop/fixtures/published-files/main.tsx |
| credential | protocol/product/manifest.json:53 | 3 | 3 | — | linked-devices.mjs, scripts/smoke-auth.mjs, share-dialog.mjs |
| github | protocol/product/manifest.json:709 | 6 | 4 | connect, cancel | github-live-events.mjs, s:github.mjs |
| githubApp | protocol/product/manifest.json:1714 | 2 | 0 | read, register |  |
| mcp | protocol/product/manifest.json:487 | 5 | 5 | — | lib/open-failure-evidence.mjs, verification/desktop/fixtures/app-review/main.tsx |
| mcpServers | protocol/product/manifest.json:517 | 6 | 3 | inspect, authorize, revoke | mcp-servers-gateway.mjs, linked-devices.mjs |

**devices**

| namespace | source | methods | covered | uncovered methods (no direct harness call) | covering files (sample) |
|---|---|---|---|---|---|
| agent37 | protocol/product/manifest.json:1086 | 3 | 0 | status, save, disconnect |  |
| auth | protocol/product/manifest.json:11 | 1 | 1 | — | scripts/smoke-auth.mjs, scripts/smoke-conversation.mjs, gateway-pairing.mjs |
| cloud | protocol/product/manifest.json:1104 | 19 | 3 | read, choose, aws.profiles, aws.begin, aws.read, aws.plan, aws.back, aws.approve, aws.remove, aws.again, aws.close, aws.gateway, boxes.create, boxes.ensure, boxes.rename, boxes.delete | s:cloudbox.mjs |
| devices | protocol/product/manifest.json:727 | 1 | 1 | — | s:orgLink.mjs |
| pairing | protocol/product/manifest.json:655 | 9 | 9 | — | linked-devices.mjs, lib/grant-chat.mjs, s:peer.mjs |
| phone | protocol/product/manifest.json:637 | 3 | 0 | endpoint, authorize, status |  |
| preview | protocol/product/manifest.json:1116 | 1 | 0 | open* |  |
| remote | protocol/product/manifest.json:781 | 4 | 1 | add*, remove, credential* | s:remoteHost.mjs, verification/host-service/remote-host.mjs |
| server | protocol/product/manifest.json:23 | 5 | 1 | reach, activity, drain, reopen | scripts/smoke-auth.mjs, scripts/smoke-connect.mjs, conversation-unread.mjs |
| session | protocol/product/manifest.json:5 | 2 | 2 | — | scripts/smoke-auth.mjs, conversation-unread.mjs, gateway-pairing.mjs |
| vault | protocol/product/manifest.json:1026 | 5 | 2 | setup, changePassphrase, lock | s:cloudbox.mjs, s:projectPlace.mjs, s:touchId.mjs |

**window**

| namespace | source | methods | covered | uncovered methods (no direct harness call) | covering files (sample) |
|---|---|---|---|---|---|
| attachment | protocol/product/manifest.json:367 | 2 | 0 | begin, write* |  |
| browser | protocol/product/manifest.json:167 | 1 | 0 | loginCode |  |
| terminal | protocol/product/manifest.json:1266 | 13 | 6 | open*, history*, close*, rename*, resumeSettings*, setResumeSettings*, forgetSaved* | terminal-overview.mjs, share-dialog.mjs |
| voice | protocol/product/manifest.json:1242 | 4 | 2 | saveKey, startCall | conversation-stress.mjs, s:voice.mjs |
| workspace | protocol/product/manifest.json:891 | 4 | 1 | answer*, arrange, closePane | conversation-unread.mjs, linked-devices.mjs, share-dialog.mjs |

`*` = in surface-exclusions.json. Out of scope by decision: none of the methods (no doc found excluding a method from e2e).

### 2e. Desktop places (src/desktop)

| surface | source | area | covered today by | out of scope? |
|---|---|---|---|---|
| Panes view / split panes | src/desktop/workspace/model/shown-window.ts:57; src/desktop/split-panes/ | window | vds/drag.mjs, focus.mjs, smoke.mjs, perf-budget.mjs, `window` | no |
| Agents overview | shown-window.ts:58 | window | vds/ambient-overview.mjs, terminal-overview.mjs, `control` | no |
| Widget pane / right panel | shown-window.ts:59; src/desktop/widgets/ | apps | vds/widgets.mjs, mcp-apps.mjs, `panel` | no |
| Pane kinds session/widget/terminal | src/desktop/workspace/model/pane-item.ts:30-34 | window | `terminal`, `resume`, vds/terminal-overview.mjs | no |
| Issues layout (all / page / project / panes) | src/desktop/issues/adapters/store/places-slice.ts:6-10 | issues | `issueBoard`, `issueSidebar`, `projectTabs`, `projectChats`, vds/issues-board.mjs | no |
| Needs you | src/desktop/issues/ui/needs-you-link.ts; src/desktop/ui/desktop-window.tsx | issues | `needsYou`, `issueAnswer`, `waitingRow`, vds/question-pages.mjs | no |
| Browser tabs | src/desktop/browser/ | window | `browserTab`, vds/native-browser-pane.mjs | no |
| Voice | src/desktop/voice/ | window | `voice`, vds/talk-permission-handoff.mjs | no |
| Subagents | src/desktop/subagents/ | turns | vds/subagents.mjs, `delegate` | no |
| Shares | src/desktop/shares/ | sharing | vds/share-dialog.mjs, `resourceShareUse` | no |
| Teams | src/desktop/teams/ | sharing | `teams`, vds/teams.mjs | no |
| Usage | src/desktop/usage/ | enterprise | `usageTab`, `usageSummary` | no |
| Org link | src/desktop/org-link/ | enterprise | `orgLink` | no |
| Clouds (Add a cloud, AWS) | src/desktop/clouds/ | enterprise | `awsSetup`, vds/aws-setup-shots.mjs | no |
| Devices | src/desktop/devices/ | devices | `gatewayPairing`, `cloudbox`, vds/linked-devices.mjs | no |
| Installed apps | src/desktop/installed-apps/ | apps | `apps`, `appDesktop`, `dynamicApps` | no |
| App mode (Simple/Advanced) | src/desktop/app-mode/ | window | `appMode` | no |
| Capture | src/desktop/capture/ | window | none found | no |
| Settings › Appearance (light or dark, header, motion) | src/desktop/settings/model/settings-catalogue.ts:6-11 | window | `seeThrough` (motion), vds/settings-page.mjs | no |
| Settings › Workspace (layout, sessions, keyboard) | settings-catalogue.ts:15-23 | window | `sidebarView`, vds/columns.mjs | no |
| Settings › Chat settings › Decisions | settings-catalogue.ts:29-34 | turns | partial: `groupAsk` pauses auto-pick over the wire (groupAsk.mjs:76); the settings rows: none | no |
| Settings › Terminal › Resume | settings-catalogue.ts:40-46 | window | `resume` | no |
| Settings › Connections › MCP servers | settings-catalogue.ts:56 | apps | `mcp`, vds/mcp-servers-gateway.mjs | no |
| Settings › Connections › Accounts | settings-catalogue.ts:61 | turns | `agentAccounts`, `github`, `boatSignIn`, `voice` | no |
| Settings › Connections › Linked devices | settings-catalogue.ts:66 | devices | `linking`, vds/linked-devices.mjs | no |
| Settings › Connections › Gateways (SSH hosts) | settings-catalogue.ts:71 | devices | `remoteHost`, vds/ssh-hosts-shots.mjs | no |
| Settings › Teams / Organization / Usage and limits | settings-catalogue.ts:78-89 | sharing / enterprise | `teams`, `teamChatProfile`, `usageTab` | no |
| Settings › Privacy › Access (remembered rules) | settings-catalogue.ts:100 | turns | vds/settings-page.mjs:366 (row at rest) | no |
| Settings › Privacy › Native hooks | settings-catalogue.ts:105 | turns | vds/settings-page.mjs:78 (fixture `native-hooks-on`) | no |
| Settings › Advanced › Mode / Experimental / Mock agents / Setup | settings-catalogue.ts:116-131 | window / turns / devices | `appMode`, `mockAgents`, `onboarding` | no |
| Settings › About | settings-catalogue.ts:138 | window | vds/smoke.mjs opens Settings only | no |
| Vault (passphrase, Touch ID) | settings-catalogue.ts:324-331 (rows) | devices | `passphrase`, `touchId`, vds/vault.mjs | no |
| Tunnel | src/desktop/settings/model/tunnel.ts | devices | `tunnel` | no |

### Uncovered surfaces (summary)

- 14 stub steps: `attachmentGcVsHold` (window), `costLimitHard` (enterprise), `costLimitLateUsage` (enterprise), `costLimitLowered` (enterprise), `egressFailover` (enterprise), `egressLedger` (enterprise), `egressTokenRefused` (enterprise), `nativeRouting` (enterprise), `orgRouting` (enterprise), `ownerTransferVsCreate` (sharing), `replicaDrain` (enterprise), `routerStalePlacement` (enterprise), `twoOrgAgents` (enterprise), `twoOrgTelemetry` (enterprise).
- Backup/restore: only the `restore` step (prepared restore at start); no backup-create or restore-refusal story; nessa-backup Cedar (17 policies) has no direct e2e decision check.
- No e2e found: revoking a remembered permission rule, the Decisions settings rows, src/desktop/capture, browser sign-out.
- 146 of 282 protocol methods have no direct harness call (may still be reached via the window UI).

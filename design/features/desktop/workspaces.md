# Workspaces: join an organization or work locally, then switch between them

## User intent

Each gateway a person works in — **This Mac** (local) or a joined organization — is a **workspace**. You are always in exactly one active workspace, you can always see which one in the sidebar and in Settings, and you can switch between them without signing in again.

- On first launch, the window asks one question: **Join my organization** or **Work on this Mac**. Either path leads directly to a working workspace, and the other stays one click away.
- The sidebar header hosts a workspace switcher listing **This Mac** and every joined organization with its connection state (`Connected`, `Signing in`, `Signed out`, `Unreachable`), plus **Join an organization…** and **Sign out of \<org\>**.
- Switching workspaces switches the window's projects, chats, agents, and Workspace settings to the chosen workspace's gateway, while **This device** settings stay the same across switches.
- Alone on **This Mac**, General shows one People page with yourself and **Join an organization**, and nothing about teams or enterprises.

## Single-owner architecture (Gate 13)

- **Workspace list & remote clients:** Owned by `DesktopGatewayRegistry` (`src/desktop/workspace/adapters/gateway/gateway-registry-adapter.ts`). No second gateway client or subscription stream is opened.
- **Active workspace & first-launch choice:** Owned by `ActiveWorkspaceController` (`src/desktop/workspace/application/active-workspace.ts`) backed by `activeWorkspaceStore` (`src/desktop/workspace/adapters/storage/active-workspace-store.ts`), mirrored into `workspaceSlice.activeGatewayId` in Redux (just like `gateways` is mirrored from `gatewayRegistry.subscribe`).
- **Workspace-scoped gateway routing:** Owned by `activeWorkspaceClient()` in `src/desktop/dependencies.ts`, which resolves to local `source.connected()` when `activeWorkspaceId === LOCAL_GATEWAY_ID` or `gatewayRegistry.remoteClient(activeWorkspaceId)` when an organization workspace is active. Workspace-scoped Settings adapters (`teams`, `usage`, `agentRuntimes`, `mcpServers`, `nessaCloudWebhooks`, `decisionSettings`, `replyStyle`, `nessaCloud`, `github`, `voiceKey`, `boat`, `agent37`) route through this single seam.
- **Policy & invite capability:** Owned by the active workspace's gateway (Cedar authorization + `organization.getMembershipSource` RPC). The frontend never checks local roles or predicts Cedar permissions.

## State and ordering table (Gate 15)

| State / Event | Precondition | Next state | Side effect / invariant |
|---|---|---|---|
| `init(stored, gateways)` | `stored.chosen === false` and no joined orgs | `chosen = false`, `activeId = "local"` | First-launch picker is shown (cover `workspace-first-launch`) |
| `init(stored, gateways)` | `stored.chosen === true` and `stored.activeId` exists in gateways | `chosen = true`, `activeId = stored.activeId` | Window opens directly in `activeId` |
| `init(stored, gateways)` | `stored.activeId` is not in gateways (removed/unknown) | `chosen = stored.chosen`, `activeId = "local"` | Falls back safely to `This Mac` |
| `chooseLocal()` | First launch or anytime | `chosen = true`, `activeId = "local"` | Persists choice; dismisses first-launch cover |
| `joinOrganizationSucceeded(gatewayId)` | Org added to `GatewayRegistry` | `chosen = true`, `activeId = gatewayId` | Persists choice; dismisses first-launch/join dialog; switches window & Settings to `gatewayId` |
| `switchWorkspace(gatewayId)` | `gatewayId` is `"local"` or a joined org in registry | `chosen = true`, `activeId = gatewayId` | Persists `activeId`; projects, chats, agents, and Workspace settings scope to `gatewayId`; Device settings unchanged |
| `switchWorkspace(unknownId)` | `unknownId` not in registry | No change (stays on current `activeId`) | Ignores stale/unknown workspace id |
| `signOutOrganization(gatewayId)` | Org is in registry | Org removed from registry; if `activeId === gatewayId`, `activeId = "local"` | Credential cleared; window returns cleanly to `This Mac` if signed-out org was active |
| `gatewaysUpdated(gateways)` | Active org removed externally | If `activeId !== "local"` and `!gateways.some(g => g.gatewayId === activeId)`, `activeId = "local"` | Never leaves the window stranded on a removed workspace |
| `workspaceStatus(gateway)` | Any `GatewaySnapshot` | Projected `WorkspaceConnectionLabel`: `Connected` / `Signing in` / `Signed out` / `Unreachable` | Total mapping over `GatewayConnectionState` (no wildcard) |

## Requirements

- **WORKSP-001** [property]: Pure active-workspace selection (`src/desktop/workspace/model/active-workspace.ts`) preserves the invariant that `activeWorkspaceId` is always either `LOCAL_GATEWAY_ID` or an existing organization gateway in the registry, across every combination of init, switch, join, sign-out, and gateway-removal events; and `workspaceConnectionLabel` maps every `GatewayConnectionState` exhaustively to `Connected`, `Signing in`, `Signed out`, or `Unreachable`.
- **WORKSP-002**: First launch offers **Join my organization** and **Work on this Mac**. Choosing **Work on this Mac** enters the local workspace immediately; choosing **Join my organization** lets the user enter an organization address (or invite link) and sign in with its identity provider, making that organization the active workspace.
  Required scenarios: first-launch-local, first-launch-join-org
- **WORKSP-003**: The sidebar workspace switcher displays the active workspace's name and lists **This Mac** alongside every joined organization with its connection state, plus **Join an organization…** and **Sign out of \<org\>**. Switching between **This Mac** and a joined organization switches projects, chats, and agents without signing in again; signing out removes the organization and returns to **This Mac** if it was active.
  Required scenarios: switch-workspaces, sign-out-org
- **WORKSP-004**: Settings lists **This device** settings apart from **Workspace** settings, names the environment a page changes once, in the picker on the page title's row ([Settings for all environments or one](settings-environments.md)), keeps **This device** settings unchanged across workspace switches, and routes **Workspace** settings (People, Teams, Organization, Usage and limits, Installed agents, MCP servers, Webhooks, Chat, Accounts) to the active workspace's gateway, or to the environment picked there.
  Required scenarios: settings-device-vs-workspace-split, hosted-org-people-and-teams
- **WORKSP-005** [property]: Settings lists only pages about what the person belongs to. The active workspace's gateway answers it: nobody else can sign in (`organization.getMembershipSource` reports `managed: false, source: undefined`) is **alone**; any other answer, and refusing the question to someone who is not an admin, is an **organization**, and an **enterprise** too when `enterprise.get` reports `ofOne: false` or that its view has not arrived. Leaving an enterprise takes its page away. Until the gateway answers, This Mac counts as alone and a joined organization as an organization. Alone, General lists People and Usage and limits, and none of Teams, Organization and Enterprise is listed, opened or found in search, so there is no third tab. People shows the person and one action, **Join an organization**. Usage and limits shows the total, limit and days with no grouping. In an organization the third tab carries the name of the active workspace's organization ("Organization" while there is none to show), whatever the environment picker on a page says, and lists People, Teams, Organization and Usage and limits; Enterprise joins them only in an enterprise. A Teams, Organization or Enterprise page asked for and not listed opens People. Their environment picker leaves out This Mac unless it is the active workspace. Alone, New project offers no team owner, and a chat offers no way to Settings › Organization.
  Required scenarios: alone-sees-people-and-usage-in-general, enterprise-only-in-an-enterprise, leaving-takes-the-page-away, member-is-not-alone
- **WORKSP-006**: End-to-end desktop story covers the full journey: first launch → join a hosted mock organization → invite from People (verified on the hosted gateway's invite list) → switch to This Mac (verifying People alone, with no organization tab and no invite action) → switch back to the organization without signing in again.
  Required scenarios: first-launch-join-invite-switch

## Plan

- [x] `model-and-controller` Add pure `active-workspace.ts` model, `active-workspace-store.ts` persistence seam, `ActiveWorkspaceController`, and Redux `activeGatewayId` sync.
- [x] `gateway-routing` Route workspace-scoped adapters in `src/desktop/dependencies.ts` through `activeWorkspaceClient()`, and scope sidebar sections/sessions/models/runtimes to `activeGatewayId`.
- [x] `first-launch-and-switcher` Build first-launch cover (`workspace-first-launch`), sidebar `WorkspaceSwitcher` with Join & Sign-out, invite-link parsing in `AddOrganization`, and Devices workspace labels.
- [x] `settings-split` Split Settings navigation into **This device** vs **Workspace**, show active workspace name in Settings header & pages, update `PeopleTab`/`TeamsTab`/`UsageTab`/`AgentRuntimesTab`/`WebhooksTab` to follow `activeGatewayId`, and give someone alone People and Usage and limits in General with "Join an organization".
- [x] `verification-and-docs` Add unit/property tests, register new screens in `coherence-screens.mjs`, add `verification/eval/enterprise/stories/workspaces-first-launch-and-switch.ts`, update affected `docs/state/` pages, and run authority + visual coherence reviews.

## Verification

- WORKSP-001 (`[WORKSP-001|property]`): `src/desktop/workspace/model/active-workspace.test.ts` (exhaustive state x event invariant and `workspaceConnectionLabel` coverage), plus `src/desktop/workspace/adapters/storage/active-workspace-store.test.ts`, `src/desktop/workspace/application/active-workspace.test.ts`, and `src/desktop/workspace/adapters/store/active-workspace-sync.test.ts`.
- WORKSP-002: `src/desktop/workspace/ui/workspace-first-launch.test.tsx` and `src/desktop/devices/ui/add-organization.test.tsx` (first-launch choice between local and organization, invite-link parsing, and cover dismissal).
- WORKSP-003: `src/desktop/workspace/ui/workspace-switcher.test.tsx` (active workspace indicator, connection status labels, switching between This Mac and joined organizations, Join an organization, and Sign out fallback to This Mac).
- WORKSP-004 (`[WORKSP-004|test|settings-device-vs-workspace-split]`, `[WORKSP-004|test|hosted-org-people-and-teams]`): `src/desktop/settings/model/settings-catalogue.test.ts` and `src/desktop/settings/ui/settings-workspace-split.test.tsx`.
- WORKSP-005 (`[WORKSP-005|property]`): `src/desktop/settings/model/belonging.test.ts` walks every answer, device and page. `[WORKSP-005|test|alone-sees-people-and-usage-in-general]` `[WORKSP-005|test|enterprise-only-in-an-enterprise]`, `[WORKSP-005|test|leaving-takes-the-page-away]` and `[WORKSP-005|test|member-is-not-alone]` in `src/desktop/settings/ui/settings-workspace-split.test.tsx`; the eval story `verification/eval/enterprise/stories/enterprise-settings-window.ts` checks the same in a window on a running gateway.
- WORKSP-006: End-to-end desktop story `verification/eval/enterprise/stories/workspaces-first-launch-and-switch.ts` (first launch, join hosted organization, invite from People, switch to This Mac, switch back without signing in again).

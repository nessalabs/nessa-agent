# Workspaces: Personal and the teams you are in, and switching between them

## User intent

Each place a person works in is a **workspace**: **Personal**, which is this device and always there, or a team they joined (an organization in the code and the protocol). You are always in exactly one active workspace, and you can switch between them without signing in again. A machine is not a workspace: machines live in Devices.

- The window opens in **Personal** the first time and asks nothing. Joining a team is one click away in Settings › Teams.
- Once there is a team, the sidebar header hosts a workspace switcher listing **Personal** and every team with its connection state (`Connected`, `Signing in`, `Signed out`, `Unreachable`), plus **Join a team…**, **Reconnect to \<team\>** while the active team is not connected and its sign-in still holds, and **Sign out of \<team\>**. Alone there is nothing to switch, so the switcher is not there.
- Switching workspaces switches the window's projects, chats, agents, and Workspace settings to the chosen workspace's gateway, while **This device** settings stay the same across switches.
- Settings › Teams is the one place that lists them all and joins another. In a team, Settings has a **Team** tab about the active one.

What the window calls things, and what the code and the protocol call them:

| In the window | In the code |
|---|---|
| Team | organization |
| Group (inside a team) | group, or team in `src/desktop/teams` |
| Company (several teams) | enterprise |
| Details | the organization page |

## Single-owner architecture (Gate 13)

- **Workspace list & remote clients:** Owned by `DesktopGatewayRegistry` (`src/desktop/workspace/adapters/gateway/gateway-registry-adapter.ts`). No second gateway client or subscription stream is opened.
- **Active workspace:** Owned by `ActiveWorkspaceController` (`src/desktop/workspace/application/active-workspace.ts`) backed by `activeWorkspaceStore` (`src/desktop/workspace/adapters/storage/active-workspace-store.ts`), mirrored into `workspaceSlice.activeGatewayId` in Redux (just like `gateways` is mirrored from `gatewayRegistry.subscribe`).
- **Workspace-scoped gateway routing:** Owned by `activeWorkspaceClient()` in `src/desktop/dependencies.ts`, which resolves to local `source.connected()` when `activeWorkspaceId === LOCAL_GATEWAY_ID` or `gatewayRegistry.remoteClient(activeWorkspaceId)` when an organization workspace is active. Workspace-scoped Settings adapters (`teams`, `usage`, `agentRuntimes`, `mcpServers`, `nessaCloudWebhooks`, `decisionSettings`, `replyStyle`, `nessaCloud`, `github`, `voiceKey`, `boat`, `agent37`) route through this single seam.
- **Policy & invite capability:** Owned by the active workspace's gateway (Cedar authorization + `organization.getMembershipSource` RPC). The frontend never checks local roles or predicts Cedar permissions.

## State and ordering table (Gate 15)

| State / Event | Precondition | Next state | Side effect / invariant |
|---|---|---|---|
| `init(nothing stored, gateways)` | First launch | `activeId = "local"` | Window opens in Personal; nothing is asked |
| `init(stored, gateways)` | `stored.activeId` exists in gateways | `activeId = stored.activeId` | Window opens directly in `activeId` |
| `init(stored, gateways)` | `stored.activeId` is not in gateways (removed/unknown) | `activeId = "local"` | Falls back safely to Personal |
| `joinOrganizationSucceeded(gatewayId)` | Org added to `GatewayRegistry` | `activeId = gatewayId` | Persists `activeId`; closes the join dialog; switches window & Settings to `gatewayId` |
| `switchWorkspace(gatewayId)` | `gatewayId` is `"local"` or a joined org in registry | `activeId = gatewayId` | Persists `activeId`; projects, chats, agents, and Workspace settings scope to `gatewayId`; Device settings unchanged |
| `switchWorkspace(unknownId)` | `unknownId` not in registry | No change (stays on current `activeId`) | Ignores stale/unknown workspace id |
| `signOutOrganization(gatewayId)` | Org is in registry | Org removed from registry; if `activeId === gatewayId`, `activeId = "local"` | Credential cleared; window returns to Personal if signed-out org was active |
| `gatewaysUpdated(gateways)` | Active org removed externally | If `activeId !== "local"` and `!gateways.some(g => g.gatewayId === activeId)`, `activeId = "local"` | Never leaves the window stranded on a removed workspace |
| `workspaceStatus(gateway)` | Any `GatewaySnapshot` | Projected `WorkspaceConnectionLabel`: `Connected` / `Signing in` / `Signed out` / `Unreachable` | Total mapping over `GatewayConnectionState` (no wildcard) |

## Requirements

- **WORKSP-001** [property]: Pure active-workspace selection (`src/desktop/workspace/model/active-workspace.ts`) preserves the invariant that `activeWorkspaceId` is always either `LOCAL_GATEWAY_ID` or an existing organization gateway in the registry, across every combination of init, switch, join, sign-out, and gateway-removal events; and `workspaceConnectionLabel` maps every `GatewayConnectionState` exhaustively to `Connected`, `Signing in`, `Signed out`, or `Unreachable`.
- **WORKSP-002**: The first launch opens in **Personal** and asks nothing. Joining a team lets the person enter its address (or invite link) and sign in with its identity provider, and makes that team the active workspace. A later launch opens where the person left off, or in Personal if that team is gone.
  Required scenarios: starts-in-personal
- **WORKSP-003**: The sidebar workspace switcher is there only while the person is in at least one team. It displays the active workspace's name and lists **Personal** alongside every team by its own name with its connection state, plus **Join a team…** and **Sign out of \<team\>**. Switching between **Personal** and a team switches projects, chats, and agents without signing in again; signing out removes the team and returns to **Personal** if it was active, and the switcher goes with the last team, handing keyboard focus to the sidebar.
  Required scenarios: personal-and-teams, switch-workspaces, goes-with-the-last-team
- **WORKSP-004**: Settings lists **This device** settings apart from **Workspace** settings, names the environment a page changes once, in the picker on the page title's row ([Settings for all environments or one](settings-environments.md)), keeps **This device** settings unchanged across workspace switches, and routes **Workspace** settings (People, Groups, Usage and limits, Details, Company, Installed agents, MCP servers, Webhooks, Chat, Accounts) to the active workspace's gateway, or to the environment picked there. The pages of the Team tab have no environment picker: the team named below the tab is the one they are about.
  Required scenarios: settings-device-vs-workspace-split, hosted-org-people-and-teams
- **WORKSP-005** [property]: Settings lists only pages about what the person belongs to. The active workspace's gateway answers it: nobody else can sign in (`organization.getMembershipSource` reports `managed: false, source: undefined`) is **alone**; any other answer, and refusing the question to someone who is not an admin, is a **team**, and a team in a **company** when `enterprise.get` reports `ofOne: false` or that its view has not arrived. Leaving a company takes its page away. Until the gateway answers, This Mac counts as alone and a joined team as a team. General always has one **Teams** page: Personal and every team, each with its connection state ("This device" for Personal while it is connected), a click to switch once there are several, a check on the active one, and one action, **Join a team**. Alone, there is no third tab: General also lists Usage and limits (total, limit and days, no grouping), and People, Groups, Details and Company are not listed, opened or found in search. Asking for one opens Teams. New project offers no team owner, and a chat offers no way to Settings › Details. In a team, in Simple mode as in Advanced, the third tab is called **Team**, whichever team it is about. Below it stands the team's name, or with several teams a menu that switches between them. It lists People, Groups, Usage and limits and Details, and Company only in a company. Switching teams stays in the tab: a page the new team does not list, or has not answered for yet, shows People until it is listed. Sharing chats and projects is offered to whoever is in any team, in either mode; to someone in none, the Sharing outside a team feature offers it.
  Required scenarios: teams-page-lists-spaces, team-tab-names-the-team, team-tab-stays-while-switching, alone-sees-teams-and-usage-in-general, enterprise-only-in-an-enterprise, leaving-takes-the-page-away, member-is-not-alone
- **WORKSP-006**: End-to-end desktop story covers the full journey: a first launch without a switcher → join a hosted mock organization from Settings › Teams → invite from People (verified on the hosted gateway's invite list) → switch to Personal (verifying Teams lists both, with no Team tab and no invite action) → switch back to the organization without signing in again.
  Required scenarios: join-invite-switch

## Plan

- [x] `model-and-controller` Add pure `active-workspace.ts` model, `active-workspace-store.ts` persistence seam, `ActiveWorkspaceController`, and Redux `activeGatewayId` sync.
- [x] `gateway-routing` Route workspace-scoped adapters in `src/desktop/dependencies.ts` through `activeWorkspaceClient()`, and scope sidebar sections/sessions/models/runtimes to `activeGatewayId`.
- [x] `switcher` Build the sidebar `WorkspaceSwitcher` with Join & Sign-out, invite-link parsing in `AddOrganization`, and Devices workspace labels.
- [x] `settings-split` Split Settings navigation into **This device** vs **Workspace**, show active workspace name in Settings header & pages, update `PeopleTab`/`TeamsTab`/`UsageTab`/`AgentRuntimesTab`/`WebhooksTab` to follow `activeGatewayId`, and give someone alone Teams and Usage and limits in General with "Join a team".
- [x] `verification-and-docs` Add unit/property tests, register new screens in `coherence-screens.mjs`, add `verification/eval/enterprise/stories/workspaces-join-and-switch.ts`, update affected `docs/state/` pages, and run authority + visual coherence reviews.

## Verification

- WORKSP-001 (`[WORKSP-001|property]`): `src/desktop/workspace/model/active-workspace.test.ts` (exhaustive state x event invariant and `workspaceConnectionLabel` coverage), plus `src/desktop/workspace/adapters/storage/active-workspace-store.test.ts`, `src/desktop/workspace/application/active-workspace.test.ts`, and `src/desktop/workspace/adapters/store/active-workspace-sync.test.ts`.
- WORKSP-002 (`[WORKSP-002|test|starts-in-personal]`): `src/desktop/workspace/application/active-workspace.test.ts`; `src/desktop/devices/ui/add-organization.test.tsx` covers the address and invite-link parsing.
- WORKSP-003: `[WORKSP-003|test|personal-and-teams]` in `src/desktop/workspace/model/active-workspace.test.ts`; `[WORKSP-003|test|switch-workspaces]`, `[WORKSP-003|test|reconnects-a-team]` and `[WORKSP-003|test|goes-with-the-last-team]` in `src/desktop/workspace/ui/workspace-switcher.test.tsx` (active workspace, connection labels, switching, signing out back to Personal). The dialog test in the same file shows the switcher absent before the first team and present after it.
- WORKSP-004 (`[WORKSP-004|test|settings-device-vs-workspace-split]`, `[WORKSP-004|test|hosted-org-people-and-teams]`): `src/desktop/settings/model/settings-catalogue.test.ts` and `src/desktop/settings/ui/settings-workspace-split.test.tsx`.
- WORKSP-005 (`[WORKSP-005|property]`): `src/desktop/settings/model/belonging.test.ts` walks every answer, device and page. `[WORKSP-005|test|teams-page-lists-spaces]`, `[WORKSP-005|test|team-tab-names-the-team]`, `[WORKSP-005|test|team-tab-stays-while-switching]` (in Simple mode), `[WORKSP-005|test|alone-sees-teams-and-usage-in-general]`, `[WORKSP-005|test|enterprise-only-in-an-enterprise]`, `[WORKSP-005|test|leaving-takes-the-page-away]` and `[WORKSP-005|test|member-is-not-alone]` in `src/desktop/settings/ui/settings-workspace-split.test.tsx`; the eval story `verification/eval/enterprise/stories/enterprise-settings-window.ts` checks the same in a window on a running gateway.
- WORKSP-006: End-to-end desktop story `verification/eval/enterprise/stories/workspaces-join-and-switch.ts` (no switcher while alone, join from Settings › Teams, invite from People, switch to Personal, switch back without signing in again).

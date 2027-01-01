---
id: "desktop-workspace-open-search-and-change-desktop-settings"
title: "open, search, and change desktop settings"
kind: "statechart"
status: "implemented"
sourceRevision: "c588a0cd23803dd2c32b283b0bc7d70d214acd00"
summary: "Settings opens inside the desktop."
parent: "desktop-workspace"
sources:
  - "src/desktop/ui/desktop-window.tsx"
  - "src/desktop/settings/ui/settings-view.tsx"
  - "src/desktop/settings/ui/settings-surface.tsx"
  - "src/desktop/settings/ui/use-settings-surface.ts"
  - "src/desktop/settings/ui/settings-layout.tsx"
  - "src/desktop/settings/ui/over-open-dialog.tsx"
  - "src/desktop/settings/ui/settings-masthead.tsx"
  - "src/desktop/settings/model/settings-catalogue.ts"
  - "src/desktop/settings/model/settings-shape.ts"
  - "src/desktop/settings/model/belonging.ts"
  - "src/desktop/settings/ui/belonging-context.tsx"
  - "src/desktop/settings/ui/settings-tabs.tsx"
  - "src/desktop/settings/ui/environment-context.tsx"
  - "src/desktop/settings/ui/environments-provider.tsx"
  - "src/desktop/settings/model/environment-reach.ts"
  - "src/desktop/settings/model/environment-values.ts"
  - "src/desktop/settings/ui/settings-controls.tsx"
  - "src/desktop/dependencies.ts"
  - "src/desktop/adapters/stored-preference.ts"
  - "src/desktop/adapters/workspace-layout-preference.ts"
  - "src/desktop/settings/ui/settings-view.test.tsx"
  - "src/desktop/settings/ui/settings-workspace-split.test.tsx"
  - "src/desktop/settings/model/settings-catalogue.test.ts"
  - "src/desktop/adapters/stored-preference.test.tsx"
  - "src/desktop/ui/desktop-window.test.tsx"
  - "src-tauri/src/settings.rs"
  - "src-tauri/src/tray.rs"
diagramLinks:
  Settings: desktop-settings-action-owners
---

# open, search, and change desktop settings

Settings opens inside the desktop. Search helps find a preference, and changing a working control updates its local setting.

Some catalogue entries are prototypes or unavailable controls. Their presence does not mean they save a provider credential or change an agent. Escape follows the settings view's return behavior.

```mermaid
stateDiagram-v2
    [*] --> Workspace
    Workspace --> Settings: Identity or settings chord / inert background
    Settings --> Settings: Search hit / select category and tab
    Settings --> Settings: Link on a page / open the tab that owns it
    Settings --> Settings: Wired preference / write and publish same-window event
    Settings --> Settings: Storage denied / keep current-window value
    Settings --> Settings: Escape / retain surface
    Settings --> Workspace: Return control / restore layout
    note right of Settings
        Prototype controls are unsaved local state.
        Pending actions are disabled.
        Provider credentials and gateway policy have
        separate authoritative owners.
    end note
```

## Settings catalogue

Each category's file under `model/pages/` owns its names, descriptions, search
terms, and the order of its tabs and settings. A setting is listed inside the tab
that a search for it opens. Show session list and ⌘-click opens beside are
listed under Layout, though the page draws them with Sessions. The catalogue owns the order of categories and search. Tab IDs are unique across categories, so a
tab ID selects one category. A feature-hidden category appears neither in
the sidebar nor in search. Search prefers a full label prefix, then word
prefixes in the label, then other label matches, and finally matches in
keywords or details. Entries of equal rank retain catalogue
order: every category and tab first, then settings, page by page.

Connections opens on Integrations rather than Accounts. Accounts reads the
vault, so opening Connections alone must not prompt for a vault passphrase.
A setting that does not apply in the selected workspace layout is disabled
and names the layout where it applies.

A page sends the person to another tab through `SettingsOpenTab`
(`openTab` in `use-settings-surface.ts`): it selects the tab's category and
tab as a search hit does, without marking a search result. Settings ›
Plugins (PLUGIN-017, `ui/plugins-tab.tsx`) uses it to send each card that is
not an app on to the page that owns it. An installed app is settled on its own
Plugins page (PLUGIN-022), its permissions in Nessa included (PLUGIN-019). Of
its other sources Plugins only reads; it also adds a plugin it offers
(PLUGIN-018), which the installed apps' setup sheet asks about and installs, and
updates one Nessa made to the version Nessa ships (PLUGIN-020), which asks there
only when it asks for more. `openTab` and a search hit's `go` select through one
step; only
`go` marks the result picked. A page that drills into an item of its own
claims the page header with `useOwnHeader` (`SettingsOwnHeader`): while it
holds it, the masthead and the bar's small title are not drawn, and the
item's own title is the page's heading.
Choosing a category, from the sidebar, a search result or `openTab`, also
counts in `SettingsPageChosen`, even when it is the category already shown;
a page that drilled into an item goes back to its top level when the count
changes, so choosing it again gives back the masthead and the bar's title.

Plugins is a `workspace` category whose cards are of both scopes: installed
apps and MCP servers are the workspace gateway's, while each agent's own
hooks and the cookie helpers are this computer's. Those cards say "On this
computer" as their author, as the Browser tab's helpers do.

Choosing light or dark changes every colour at once, so the window crossfades as one
surface instead of each part running its own transition. Setup can be replayed
only where there is a native setup window to open; elsewhere the row says so
instead of offering a button that does nothing.

## This device and Workspace settings

Every category's file under `model/pages/` classifies it as either `device`
(**This device**) or `workspace` (**Workspace**). The Settings navigation
sets **This device** categories apart from **Workspace** categories with a gap.
**This device** settings stay unchanged when switching workspaces.

An environment is one gateway of the window: this Mac, a cloud box or a joined
organization. With two or more, a page whose settings live on a gateway has an
environment picker at the end of its title's row
(`environmentReach` in `model/environment-reach.ts`). Chat starts on **All
environments** and sends one change to each connected one; a setting whose
values differ says so, and an environment that was offline or refused the
change is named under it for as long as the window is open. A page of one environment (Accounts, Installed
agents and others) starts on the active workspace and names the
environment it shows. Picking one never switches the window's workspace. The
states of one environment are in
[Settings for all environments or one](../../../../../design/features/desktop/settings-environments.md).

Without a pick, workspace-scoped Settings adapters (`teams`, `usage`, `agentRuntimes`,
`mcpServers`, `nessaCloudWebhooks`, `decisionSettings`, `replyStyle`,
`nessaCloud`, `github`, `boat`, `agent37`, and `rentedMachines`) route through the single
`activeWorkspaceClient()` seam in `src/desktop/dependencies.ts`. In
**Personal**, that seam resolves to the local gateway; on a joined
organization, it resolves to `gatewayRegistry.remoteClient(activeWorkspaceId)`.
For an environment picked in Settings, the same adapters are built over that
gateway's own client (`settingsEnvironments`). Switching workspaces reloads workspace-scoped Settings pages against the newly
active gateway. `voiceKey` remains device-scoped alongside `voice` on the local
gateway (`source.connected()`), and its Voice row in Accounts is shown only when
**Personal** is active.

In **Personal** (where `organization.getMembershipSource` reports an unmanaged local gateway),
the person is alone: `placeOf` puts Usage and limits in General and lists none of People,
Groups, Details and Company, so the third tab is gone. In a team that tab is called
"Team", and `TeamPicker` names the active team below it, as a menu once there are
several. General's Teams page (`SpacesTab`) lists Personal and every team from the active
workspace's snapshot and switches between them. Its **Join a team** emits
`join-organization` to open the window's one Join a team dialog (`JoinOrganizationHost`)
in front of Settings. A page asked for and not listed opens Teams when alone, and People
in a team. Company is listed only when `enterprise.get` reports an enterprise of more
than one organization. Checked by WORKSP-004 and WORKSP-005.

A modal pop-up that is already open, such as a chat opened over a project, holds the
whole window's pointer, scrolling and keyboard. Settings opened over one therefore takes its
own place on the same stack (`OverOpenDialog`): it works at once, nothing pressed in it
reaches the pop-up, and closing it hands the window back. Checked by SETPAGE-002.

## Further reading

[Source](../../../../../src/desktop/ui/desktop-window.tsx) · [Related source](../../../../../src/desktop/settings/ui/settings-view.tsx) · [Related tests](../../../../../src/desktop/settings/ui/settings-view.test.tsx)

## Pending settings actions

[Native-hook saves and notification permission requests](settings-action-owners.md)
have their own synchronous admission and source/view lifetime owners. Disabled
controls alone do not establish request coalescing or safe late settlement.

## Model coverage

Disposition: shared owner model. Window appearance and preference persistence use the shared stored-preference owner. Catalogue grouping and ranking are pure contracts, and async gateway-backed settings rows retain their own owning model pages. See [desktop-window-preferences](window-preferences.md).

Settings and switcher UI appearance were not browser-checked. These models check bounded owner decisions and do not execute React or native platform effects.

Async settings owners: [native hooks and notices](settings-action-owners.md), [MCP integrations](manage-mcp-integrations.md), [linked devices](linked-devices.md), [permission revocation](permission-rule-revocation.md), [GitHub reads](../../gateway/github-reads.md), [encrypted vault](../../gateway/local-vault.md). Provider setup/runtime download and key saving follow the [host setup owner](../../host/startup/save-provider-credentials-and-download-a-runtime.md). Opening settings is not evidence that an unsupported row performs an effect.

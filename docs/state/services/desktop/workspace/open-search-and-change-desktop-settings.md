---
id: "desktop-workspace-open-search-and-change-desktop-settings"
title: "open, search, and change desktop settings"
kind: "statechart"
status: "implemented"
sourceRevision: "9f4bb4174b76e85283e10b35f21dba86eeaf5442"
summary: "Settings opens inside the desktop."
parent: "desktop-workspace"
sources:
  - "src/desktop/ui/desktop-window.tsx"
  - "src/desktop/settings/ui/settings-view.tsx"
  - "src/desktop/settings/ui/use-settings-surface.ts"
  - "src/desktop/settings/ui/settings-layout.tsx"
  - "src/desktop/settings/model/settings-catalogue.ts"
  - "src/desktop/settings/ui/settings-tabs.tsx"
  - "src/desktop/settings/ui/settings-controls.tsx"
  - "src/desktop/adapters/stored-preference.ts"
  - "src/desktop/adapters/workspace-layout-preference.ts"
  - "src/desktop/settings/ui/settings-view.test.tsx"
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

The catalogue owns names, descriptions, search terms, and the order of
categories, tabs, and settings. Tab IDs are unique across categories, so a
tab ID selects one category. A feature-hidden category appears neither in
the sidebar nor in search. Search prefers a full label prefix, then word
prefixes in the label, then other label matches, and finally matches in
keywords or details. Entries of equal rank retain catalogue order.

Connections opens on Integrations rather than Accounts. Accounts reads the
vault, so opening Connections alone must not prompt for a vault passphrase.
A setting that does not apply in the selected workspace layout is disabled
and names the layout where it applies.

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

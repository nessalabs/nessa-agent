---
id: "desktop-workspace"
title: "Desktop workspace"
kind: "feature"
status: "mixed"
summary: "The desktop organizes sessions into panes and provides search, focus, widgets and local preferences."
parent: "desktop"
sources:
  - "src/desktop/dependencies.ts"
  - "src/desktop/workspace/application/workspace-state.ts"
  - "src/desktop/workspace/application/ports.ts"
  - "src/desktop/workspace/adapters/store/commands.ts"
  - "src/desktop/workspace/adapters/store/index-commands.ts"
  - "src/desktop/workspace/adapters/store/pane-commands.ts"
  - "src/desktop/workspace/adapters/store/session-commands.ts"
  - "src/desktop/widgets/app/model/lifecycle.ts"
diagramLinks:
  Integrations: desktop-mcp-integration-management
  Hooks: desktop-native-hook-settings
  Notices: desktop-review-notice-permission
  Permissions: desktop-permission-rule-revocation
  Devices: desktop-linked-devices
  GatewayPairing: desktop-gateway-pairing
  GatewayEntry: desktop-gateway-entry
  GatewayEntryCloudBox: desktop-gateway-entry-cloud-box
  Sharing: desktop-conversation-sharing

  SettingsActions: desktop-settings-action-owners
  CatalogFollow: desktop-workspace-catalog-follow
  DecisionReads: desktop-workspace-decision-reads
  AgentRuntimes: desktop-agent-runtimes
  F0: "desktop-workspace-open-dismiss-and-reopen-the-desktop-window"
  F1: "desktop-workspace-load-browse-and-resynchronize-the-workspace"
  F2: "desktop-workspace-start-a-workspace-session-send-and-retry"
  F3: "desktop-workspace-open-split-resize-and-close-panes"
  F4: "desktop-workspace-drag-or-move-a-session-or-pane"
  F5: "desktop-workspace-review-agents-answer-requests-and-reply-from-the-overview"
  F6: "desktop-workspace-open-a-widget-inline-in-the-panel-or-over-the-window"
  F7: "desktop-workspace-step-back-from-a-widget-and-return-to-its-conversation"
---

# Desktop workspace

The desktop organizes sessions into panes and provides search, focus, widgets and local preferences, with a right panel beside the panes.

Layout can survive navigation in memory, but a restart does not restore every pane or draft. The connection mode determines whether actions reach the gateway or a sample source.

## Connection modes

| Where the desktop runs | Workspace source |
| --- | --- |
| Native desktop window | The local gateway, after host startup is ready. The window reads it and does not start or reconcile it. |
| Browser preview with `?gateway` | The gateway session already signed in on this origin. Sign-in and renewal belong to the panel browser surface. |
| Browser preview whose query names a seeded run | The in-memory seeded workspace. Not a gateway, and not the sample. |
| Other browser previews | In-memory sample sessions, scripted replies and a pretend shell for terminals (it draws a prompt and runs nothing). These do not prove a provider or a terminal ran. |

[Backend selection](../../../../../src/desktop/model/workspace-backend.ts) chooses the mode. [Composition](../../../../../src/desktop/dependencies.ts) supplies the corresponding workspace source. Gateway mode uses server-provided MCP Apps through the same client; sample mode keeps its fixture app. A missing sandbox is still an explicit cannot-show outcome.

## Feature overview

These boxes open related pages. They are parts of the system, rather than mutually exclusive runtime states.

```mermaid
flowchart TB
    Feature["Browse this feature"]
    Integrations["Manage MCP integrations"]
    Hooks["Configure native harness hooks"]
    Notices["Enable waiting-review notifications"]
    Feature --> Integrations
    Feature --> Hooks
    Feature --> Notices
    Permissions["Revoke remembered permission rules"]
    Feature --> Permissions
    Devices["Pair, approve and revoke linked devices"]
    Sharing["Share a conversation and revoke access"]
    Feature --> Devices
    GatewayPairing["Pair a gateway with explicit Human sign-in"]
    Feature --> GatewayPairing
    GatewayEntry["Keep one owner for a remote gateway's status"]
    Feature --> GatewayEntry
    GatewayEntryCloudBox["Find a Cloud Box that stopped answering"]
    Feature --> GatewayEntryCloudBox
    Feature --> Sharing

    SettingsActions["Finish or retire a settings action"]
    Feature --> SettingsActions
    F0["Open, dismiss, and reopen the desktop window"]
    Feature --> F0
    F1["Load, browse, and resynchronize the workspace"]
    Feature --> F1
    F2["Start a workspace session, send, and retry"]
    Feature --> F2
    F3["Open, split, resize, and close panes"]
    Feature --> F3
    F4["Drag or move a session or pane"]
    Feature --> F4
    F5["Review agents, answer requests, and reply from the overview"]
    Feature --> F5
    F6["Open a widget inline, in the panel, or over the window"]
    Feature --> F6
    F7["Step back from a widget and return to its conversation"]
    Feature --> F7
    CatalogFollow["Follow each gateway's model list in the composer"]
    Feature --> CatalogFollow
    DecisionReads["Read a chat's decisions once for every place that shows them"]
    Feature --> DecisionReads
    AgentRuntimes["See and fix each agent's program in Settings"]
    Feature --> AgentRuntimes
```

## Browse flows

- [Show the chat list from its first frame](show-the-chat-list-from-its-first-frame.md)
- [Follow each gateway's model list in the composer](catalog-follow.md)
- [Read a chat's decisions once for every place that shows them](decision-reads.md)
- [See and fix each agent's program in Settings](agent-runtimes.md)
- [Manage MCP integrations](manage-mcp-integrations.md)
- [Configure native harness hooks](configure-native-hooks.md)
- [Enable waiting-review notifications](enable-review-notices.md)

- [Revoke a remembered permission rule](permission-rule-revocation.md)

- [Pair, approve and revoke a linked device](linked-devices.md)
- [Share a conversation and revoke its grant](conversation-sharing.md)
- [Link the Mac to an organization and keep its offers](org-offer-keeper.md)

- [Finish or retire a settings action](settings-action-owners.md)

- [Discover subagents and experimental features](discover-subagents-and-experimental-features.md)
- [Drag or move a session or pane](drag-or-move-a-session-or-pane.md)
- [Open, resize, expand and restore the right panel](open-resize-expand-and-restore-the-right-panel.md)
- [Fold, reveal, and resize side columns](fold-reveal-and-resize-side-columns.md)
- [Follow focus and route keyboard actions](follow-focus-and-route-keyboard-actions.md)
- [Load, browse, and resynchronize the workspace](load-browse-and-resynchronize-the-workspace.md)
- [MCP App view lifecycle](mcp-app-view-lifecycle.md)
- [Open a widget inline, in the panel, or over the window](open-a-widget-inline-in-the-panel-or-over-the-window.md)
- [Open, dismiss, and reopen the desktop window](open-dismiss-and-reopen-the-desktop-window.md)
- [Open, search, and change desktop settings](open-search-and-change-desktop-settings.md)
- [Open, split, resize, and close panes](open-split-resize-and-close-panes.md)
- [Personalize the home header and composer](personalize-the-home-header-and-composer.md)
- [Pin, archive, or close a workspace session view](pin-archive-or-close-a-workspace-session-view.md)
- [Resize and refit the panel across displays](resize-and-refit-the-panel-across-displays.md)
- [Review agents, answer requests, and reply from the overview](review-agents-answer-requests-and-reply-from-the-overview.md)
- [Search sessions and jump with the quick switcher](search-sessions-and-jump-with-the-quick-switcher.md)
- [Start a workspace session, send, and retry](start-a-workspace-session-send-and-retry.md)
- [Step back from a widget and return to its conversation](step-back-from-a-widget-and-return-to-its-conversation.md)
- [Summon or dismiss the floating panel](summon-or-dismiss-the-floating-panel.md)
- [Switch the floating panel's surface](switch-the-floating-panel-s-surface.md)
- [Trace verified pull-request contributions](trace-verified-pull-request-contributions.md)
- [Open the chat details card and a focus view](chat-details-card-and-focus-view.md)
- [Show an artifact in the focus view](artifact-view.md)
- [Open a chat image in the focus view](chat-image-view.md)
- [Quote and comment on a selection](chat-quotes.md)
- [Trace a dashboard number](dashboard-trace.md)
- [Edit a document as a draft](artifact-draft.md)
- [Save a draft](artifact-draft-save.md)
- [Keep composer drafts after a restart](composer-draft-keep.md)
- [Choose where a new chat works](chat-base-choice.md)
- [Add a chat's work from the window](chat-work-card.md)
- [Go back and forward in the window](window-trail.md)
- [Follow a change and its files](change-versions.md)
- [Follow the guide for a change](change-guide-view.md)
- [Mark files of a change reviewed](change-review-marks.md)
- [Keep one browser profile across views](browser-profile.md)
- [Restore tabs, list a download, and remember a site's answer](browser-everyday.md)
- [Grant an agent the use of a page](browser-bridge-grant.md)
- [Run a browser effect on the approved document](browser-bridge-effect.md)

## Model coverage

Disposition: component index. Navigation and ownership index, not an independent runtime state machine.

Excluded: Each linked feature retains its own model and source scope.

Source review scope: owner entry points and relevant regression declarations were inventoried against frozen source `77a6b620af4d94b234294f6d273fd74b3dfb44c7`. Existing source checkpoints are retained where this was a partial review. A model result establishes bounded design safety only. Browser appearance and interaction were not checked.

## Additional current owners

- [Talk to a conversation by voice](voice-call.md)
- [Create a channel](create-a-channel.md)
- [Share a terminal between views](share-a-terminal-between-views.md)
- [Recover provider sign-in](provider-sign-in.md)
- [Join an answer already being sent](question-answer-flights.md)
- [Inspect machines and add a device](devices-dashboard.md)

The current composition also supplies GitHub, Boat, vault and voice-key settings rows. Backend connection, encrypted credential and workspace placement owners remain under Gateway. Settings search is a catalogue contract; the catalogue alone does not prove every row has a working effect. Separate provider login is an external flow and does not clear an authentication refusal.

- [Keep a local window preference](window-preferences.md)

- [Draw only the turns near the screen and keep the reader's place](transcript-scroll.md)

## Newer placement and access tasks

The following task guides were source-reviewed at `31d023ed3e4cd60053f771d44137f6af1e1b92ca`; this addition does not advance this index’s other owner checkpoints.

- [Revoke remembered app access](revoke-remembered-app-access.md): gateway-wide app trust and fresh-list recovery.

These are source-only task guides, not additional formal passes.

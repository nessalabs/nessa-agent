/**
 * Every way the verification scripts find or drive something on the desktop
 * page, in one place. When the UI changes, this is the one file to edit.
 *
 * Prefer roles, labels and stable `data-*` attributes; class names are used
 * only where the page offers nothing steadier, and are marked as such.
 */

/** What `[data-workspace]`'s data-content says is filling the content region. */
export const content = {
  panes: "panes",
  overview: "agents",
  widget: "widget",
}

const questionTargetConsumer = "[data-question-target-consumer]"
const questionTargetActive = "[data-question-target-active]"
const committedQuestions = "[data-committed-questions]"

/** CSS selectors, grouped by the part of the window they belong to. */
export const css = {
  gatewayPairingPage: '[data-devices-page="add-gateway"]',
  gatewayPairingCommand: ".devices-gateway-command",
  gatewayPairingCode: "[data-gateway-code]",
  gatewayPairingChoice: "[data-gateway-choice]",
  gatewayPairingPhase: "[data-gateway-phase]",
  gatewayPairingFingerprint: "[data-gateway-fingerprint]",
  gatewayPairingInvitation: "[data-gateway-invitation]",
  devicesAddAction: '[data-devices-action="add"]',
  devicesBackAction: '[data-devices-action="back"]',
  devicesGatewayTile: '[data-devices-add="gateway"]',
  devicesOrganizationTile: '[data-devices-add="organization"]',
  organizationPage: '[data-devices-page="add-organization"]',
  organizationAddress: "[data-organization-address]",
  organizationSignIn: '[data-organization-action="sign-in"]',
  devicesPhoneTile: '[data-devices-add="phone"]',
  macOrganization: "[data-mac-organization]",
  channelSettingsOpen: "[data-channel-settings-open]",
  channelSettingsDialog: "[data-channel-settings]",
  localLifetimes: "[data-local-lifetimes]",
  // Committed conversation production-component fixture
  historyTabConsumer: "[data-history-tab-consumer]",
  committedFixture: "[data-committed-fixture]",
  committedControls: "[data-committed-controls]",
  questionTargetConsumer,
  questionTargetActive,
  questionTargetInputs: `${questionTargetActive} input[type="radio"]`,
  committedQuestions,
  committedQuestionInputs: `${committedQuestions} input[type="radio"]`,
  committedLimitNotice: "[data-committed-limit-notice]",
  committedNotice: '[data-committed-controls] [role="status"]',
  committedActions: "[data-committed-controls] button",

  // The details sheet's lease fixture: one published lease per page
  leaseFixture: "[data-lease-fixture]",

  // The window
  ambientGrain: ".desktop-grain", // class: the tiled, baked noise over the ambient light
  surface: "[data-surface]",
  workspace: "[data-workspace]", // carries data-content (see `content`)
  anyReady: "[data-pane-key], [data-surface]",

  // The load fallback in index.html, before the frontend mounts.
  // loadMark and startupMark must match nothing: the screens do not paint the avatar.
  loadMessage: "[data-nessa-load-message]",
  loadMark: "[data-nessa-load-mark]",
  loadTitle: "[data-nessa-load-title]",
  startupScreen: "[data-nessa-startup-screen]",
  connectingSplash: "[data-nessa-connecting]",
  vaultDialog: "[data-vault-dialog]",
  startupMark: "[data-nessa-startup-mark]",
  startupLine: "[data-nessa-startup-line]",
  startupCode: "[data-nessa-startup-code]",
  startupRestart: '[data-nessa-startup-action="restart"]',
  startupQuit: '[data-nessa-startup-action="quit"]',

  // Panes (data-pane-key is the pane's identity; data-pane-focused marks the focused one)
  pane: "[data-pane-key]",
  cornerPane: "[data-pane-key][data-split-corner]", // the top-left pane, whose header clears the window's controls when no side column is beside it
  panesAlone: "[data-workspace][data-panes-alone]", // both side columns closed: the corner pane's header steps past the controls
  focusedPane: "[data-pane-key][data-pane-focused]",
  focusBlocked:
    "[inert], [data-drag-reflow], [data-split-flying], [data-split-measuring], [data-message-arrival-waiting]",
  workspaceFlight: "[data-split-flipping], [data-split-flying]",
  paneGrid: "[data-split-grid]", // the grid the panes are laid out in — the box the drag measures
  paneHeader: ".workspace-pane-header", // class: a pane's header, which carries the drag
  paneDragHandle: "[data-drag-pane]",
  paneTitle: "[data-drag-pane] .workspace-pane-title", // class: where a pane is grabbed by its title
  titleText: ".workspace-pane-title", // class: a pane's title, in a pane or in the drag's copy of it
  paneBody: ".workspace-pane-body", // class: a pane's conversation and composer, below its header
  composer: "[data-pane-key] textarea",
  sendFailure: "[data-send-failure]", // the overview reply pill's card for a message that did not go
  unsent: "[data-unsent].workspace-unsent", // the row under a chat's message that did not go
  transcript: ".workspace-transcript", // class
  liveTime: ".workspace-live-time",
  message: ".workspace-message[data-role]", // class: one message in a transcript; data-role is user, agent or note
  unreadTurn: "[data-unread-turn]",
  transcriptToTop: ".workspace-to-top",
  dock: ".workspace-dock", // class: a conversation's composer, at its pane's foot — and a new session's home's, docked there in a small pane
  conversationDock: ".workspace-conversation .workspace-dock", // class: a conversation's composer, never a home's
  paneHome: ".workspace-pane-home", // class: a new session's home in a pane
  channelAdd: ".workspace-section-add", // class: a sidebar section's +, which opens the "New channel" flow
  newChannel: ".new-channel", // class: the "New channel" flow over the content region
  newChannelField: ".new-channel-field", // class: the flow's composer field, for the name and the notes; data-step
  newChannelAsked: ".new-channel-asked", // class: the question being asked; data-step
  newChannelAnswered: ".new-channel-answered", // class: an answered question's ✓ line; data-step
  newChannelResource: ".new-channel-resources li", // a file or folder attached to the channel being made
  newChannelDrop: ".new-channel-drop", // the drop target, while files are dragged over the flow
  homeScene: ".workspace-pane-home .desktop-header", // class: the home's night scene or picture
  greeting: ".workspace-pane-home .desktop-greeting", // class: "Working late?"
  conversationTitle: ".workspace-heading h2", // class: a conversation's title, atop its transcript
  composerCard: ".desktop-composer", // class: the composer's card
  homePage: ".desktop-home[data-page]", // class: a home whose long draft opened the page
  homeCustomize: ".workspace-pane-home .desktop-header-customize", // class: the scene's Customize control
  dragLayer: ".split-panes-layer", // class: what is carried is drawn in it, below the titlebar row
  dragTitle: ".workspace-drag-title", // class: the compact carried title
  dragGhost: ".split-panes-ghost", // class: the opaque copy the pointer carries
  dragCarrier: ".split-panes-carrier", // class: holds the copy at the pointer
  dragPlaceholder: ".split-panes-placeholder", // class: where a drop would land
  dragShield: ".split-panes-shield", // class: holds the pointer while carrying
  lifted: "[data-drag-lifted]",
  dragging: "[data-workspace][data-drag-carrying], [data-workspace][data-drag-card]",
  dropAnnouncer: "[data-workspace] .split-panes-announcer", // class: the drag's live region (`split-panes/adapters/dom/drag.ts`)

  // Widgets (ADR 326) and the sample plugin that shows them (src/desktop/widgets/fixture/)
  widgetCard: "[data-widget-inline]", // a widget's card in a message; its value says what it draws
  widgetCardRow: '[data-widget-inline="row"]', // an Open row while the app is live in its panel
  panel: "#workspace-panel", // the right panel: each chat's own; inert while hidden
  chatPanelTabs: ".workspace-panel-tabs", // class: the panel's tabs, one per widget open for the chat in front
  widgetTab: '.workspace-panel-tabs [role="tab"]', // a widget's tab in the right panel
  panelWidget: "[data-panel-widget]", // the panel's tab in front: a widget's trail, Open in Window and body
  panelWidgetHead: ".workspace-panel-widget-head", // class: that tab's trail and Open in Window
  widgetBody: "[data-widget-body]", // a widget's body in the panel or the window, where its caret lands
  widgetWindow: "[data-widget-window]", // the window: a widget over the panes
  chatArea: ".workspace-chat", // class: the content region the panes, and the window, are drawn in
  workspaceEmpty: '.workspace-empty[role="status"]', // class: why the workspace has nothing to show
  workspaceEmptyText: '.workspace-empty[role="status"] [data-slot="empty-state-title"]', // class: its sentence
  workspaceEmptyRetry: '.workspace-empty[role="status"] button', // class: its Try Again
  transcriptNote: '.workspace-transcript-note[role="status"]', // class: why a shown conversation could not be read
  transcriptNoteText: ".workspace-transcript-note p", // class: that note's sentence
  peekFailure: '.agents-peek-failure[role="status"]', // class: a peek's sentence — a conversation it could not read, or an answer it could not confirm
  widgetTrail: '[data-slot="breadcrumb"]', // a widget's way back, in its chrome
  sampleCard: "[data-sample-card]", // the sample trail's own card
  sampleView: "[data-sample-view]", // a sample widget's view; its value is the widget's id
  sampleStep: "[data-sample-step]", // a step of the trail, which opens its detail
  sampleDetail: "[data-sample-detail]", // the trail's open detail

  sampleAccessory: "[data-sample-accessory]", // the sample plugin's accessory in its session's header
  sampleSize: "[data-sample-size]", // the place's size as the sample view was told it, "<width>x<height>"
  subagentPanel: "[data-subagent-panel]", // the subagents widget's view
  subagentList: "[data-subagent-list]", // its list of children
  subagentRow: "[data-subagent-row]", // one child; data-subagent-name is the child's name
  subagentDetail: "[data-subagent-detail]", // the open child's conversation
  subagentScroll: "[data-subagent-scroll]", // the conversation's scroller
  subagentMessages: "[data-subagent-messages]", // the messages that scroller follows
  subagentStack: "[data-subagent-stack]", // the conversation's subagents, in its Chat context
  chatContextButton: "[data-chat-context-button]", // a pane header's Chat context button
  chatContext: "[data-chat-context]", // Chat context, the column on a chat pane's right
  avatarFace: '[data-slot="random-avatar-paint"]', // one face; aria-label is its name
  avatarMore: '[data-slot="avatar-stack-more"]', // the count of faces the stack does not show

  // MCP Apps (ADR 344, #349) and the fixture app the sample workspace registers (src/desktop/widgets/app/fixture/)
  appFrame: "[data-app-frame]", // an app's sandbox proxy frame; its value is the place it is drawn in
  appView: "[data-app-view]", // an app's view; its value is the view's lifecycle
  appNotice: ".widget-app-notice", // class: a notice above a running app
  // The test MCP server's review app (scripts/mcp-test-server/server.mjs), as a real server serves it
  chartApp: "#chart", // the test server's chart app: the series it drew from its tool result

  // Quick switcher (⌘K, ⌘\\)
  switcherField: '[role="dialog"] input', // the switcher's search field
  switcherResults: "#workspace-switcher-results", // the switcher's listbox

  // Shared controls (#632): the kit's components, by the slot each draws
  keyCap: "kbd", // every key cap; each must be the kit's (data-slot="kbd")
  kitRow: '[data-slot="sidebar-menu-item-row"] > [data-size]', // the kit's SidebarMenuItem control (data-size is always written; a context menu's trigger replaces data-slot)
  kitRowFrame: '[data-slot="sidebar-menu-item-row"]', // the kit's row around its control and what it lays beside it
  rowLabel: '[data-slot="sidebar-menu-item-label"], .desktop-list-row-label', // class: a row's words, in either row component
  listRow: ".desktop-list-row", // class: the window's ListRow (src/desktop/ui/list-row.tsx)
  segmentedControl: '[data-slot="segmented-control"]', // the kit's SegmentedControl
  emptyTitle: '[data-slot="empty-state-title"]', // the kit's EmptyState's words
  identityRow: ".desktop-identity", // class: the row holding the identity
  identityProduct: ".desktop-identity-words > span", // class: the identity's word after "nessa"
  identityButton: ".desktop-identity-button", // class: "nessa Studio" / "‹ nessa Studio" (src/desktop/ui/identity.tsx)
  emptyState: '[data-slot="empty-state"]', // the kit's EmptyState
  countBadge: ".workspace-badge", // class: a sidebar row's count, the kit's Badge
  litPoint: '.workspace-status:is([data-status="needs-you"], [data-status="unread"])', // class: StatusGlyph's lit points
  needsYouHeading: "#agents-needs-you", // the overview's Needs you heading
  codeBlock: ".workspace-code", // class: a code block in a transcript
  allClear: ".agents-clear", // class: the overview's "Nothing needs you" card

  // The menu-bar panel (index.html)
  panelTabs: '.nessa-chrome [data-slot="chat-tabs"]', // the panel's tab strip; data-variant="dots"
  panelCurrent: '.nessa-chrome [data-slot="chat-tabs-current"]', // the selected tab's name, leading the strip
  panelDot: '.nessa-chrome [data-slot="chat-tab-dot"]', // one page dot per tab; its [data-active] tab is the bar
  panelActiveTab: '.nessa-chrome [data-slot="chat-tab"][data-active]', // the selected tab; its menu holds View details
  panelMessages: '[data-slot="chat-tabs-messages"]', // the strip's trailing Messages button
  panelListRow: "[data-slot=conversation-history-item]", // a row of the panel's Messages list
  panelComposer: '.nessa-panel [data-slot="chat-composer-editor"]', // the panel composer's editor
  panelPlus: ".nessa-panel [data-composer-tray-trigger]", // the composer's +, opening its tray
  panelTray: '.nessa-panel .nessa-composer-tray[role="dialog"]', // the + tray while open (a closed one leaves unnamed)
  panelModelMark: ".nessa-panel .nessa-model-hint button", // the composer's model mark, the picker's trigger
  panelModelName: '.nessa-panel [data-slot="model-hint"]', // the model's name drawn above its mark after a wait
  agentDownloadRow: "[data-agent-download]", // one agent's row in Agent downloads: its name and one word
  sentBubble: '[data-slot="chat-bubble"][data-tone="sent"]', // a message the person sent, drawn in the chat accent
  undoCard: '[data-slot="undo-card"]', // the row card an archive leaves, with Undo
  randomAvatar: '[data-slot="random-avatar"]', // a conversation's painted avatar

  // Side columns
  sidebar: ".workspace-sidebar", // class
  sessionList: ".workspace-list", // class
  chat: ".workspace-chat", // class: the chat area, the panes' column
  paneEdge: ".split-panes-pane-edge", // class: the edge between two panes; data-axis, its hairline is ::after
  workspaceWindow: ".workspace-window", // class: the frame holding the workspace; data-sidebar
  titlebar: ".workspace-titlebar", // class: the window's titlebar row, 48px tall
  titlebarSidebarToggle: '.workspace-titlebar [aria-controls="workspace-sidebar"]', // the titlebar's Show/Hide Sidebar
  studio: '.desktop-identity-button[aria-label="nessa Studio Settings"]', // "nessa Studio", which opens Settings, in every layout
  sidebarViewToggle: ".sidebar-view-toggle", // nessa's mark at the sidebar's foot: flips Tasks and Places; data-view, aria-pressed
  sidebarTasks: ".workspace-sidebar-tasks", // class: the layout's own sidebar, hidden (still mounted) while Places shows
  sidebarPlace: ".sidebar-place", // class: a row in the sidebar's Places view
  placeView: '[data-cover="place-view"]', // a place's page over the content beside the sidebar; data-place
  peekEdge: ".desktop-peek-edge", // class: the strip at the folded sidebar's edge a hover reveals it from
  listSearch: ".workspace-list .workspace-search", // class: the session list's search field
  listScroll: ".workspace-list-scroll", // class: the session list's scroller
  sessionListRow: ".workspace-list [data-session-row]", // a row of the session list, not a sidebar thread
  stressSelectedSessionRow:
    '.workspace-list [data-session-row][aria-selected="true"], .workspace-thread-row[aria-current="page"]',
  stressTreeChannel: '[data-row="channel"][data-channel]',
  stressTreeDisclosure: ".workspace-disclosure",
  stressTreeMore: '[data-row="more"]',
  selectedSessionListRow: '.workspace-list [data-session-row][aria-selected="true"]', // the conversation the focused pane actually shows
  sessionRow: "[data-drag-item]", // a session a drag can carry to a pane
  sidebarEdge: '[role="separator"][aria-label="Resize Sidebar"]',

  // Approval card (arranged by its own width)
  approvalCopy: ".workspace-approval-copy",
  approvalCommandBlock: ".workspace-approval-command-block",
  approvalDeny: ".workspace-approval-deny",
  approvalAlways: 'button[data-answer="always"]',
  approvalCard: ".workspace-approval", // class
  appApprovalCard: '.workspace-approval[data-origin="app"]', // class: a review an MCP App asked for, not the agent
  agentApproval: '.workspace-approval[data-origin="agent"]', // class: a review the agent asked for, not an app
  approvalReason: ".workspace-approval-reason", // class: why the review is asking
  approvalDeadline: ".workspace-approval-deadline", // class: the countdown while a deadline is armed
  approvalActions: ".workspace-approval-actions button", // class
  approvalWord: ".workspace-approval-word", // class
  approvalHead: ".workspace-approval-head", // class: who asks, and what
  approvalHeadWords: ".workspace-approval-head-words", // class: the head's words, without its icon
  approvalCommand: ".workspace-approval-command", // class: what is asked, whole: a command, or an app's tool and its message
  approvalDisclose: ".workspace-approval-disclose", // class: Show All, which unfolds an agent's long script past its first lines

  // A message of the person's that an MCP App wrote (#390)
  messageAuthor: ".workspace-message-caption-entry[data-message-app]", // which app wrote it, on the line above its bubble
  bubble: ".workspace-bubble", // class: a message of the person's

  // Agents overview (always offered: the sidebar's entry and ⇧⌘A)
  overviewEntry: ".workspace-sidebar .agents-overview-entry", // class: the sidebar's "Agents"
  overview: ".agents-overview", // class
  overviewLayer: ".workspace-overview-layer",
  workspaceContent: ".workspace-content",
  issuesProjectRow: ".issues-side [aria-labelledby='issues-side-projects'] [data-row]", // a project's row in the Issues sidebar
  projectPage: ".project-page", // class: a project's page in the Issues layout
  projectTab: ".project-tabs [role='tab']", // a tab on a project's page, by data-tab
  overviewItem: "[data-overview-item]",
  // On the column once this open has drawn every row (`overview.tsx`).
  overviewListed: "[data-overview-listed]",
  overviewRequest: ".agents-request", // class
  overviewCommand: ".agents-request-command", // class: the command on a request row
  overviewRequestActions: ".agents-request-actions", // class: a request row's answers, at its end while pointed at or the keyboard is visibly on it
  overviewRowItem: ".agents-row-item", // class: a listed row's item
  overviewEdge: ".agents-overview-edge", // class: the resize edge between the list and the peek beside it (role=separator)
  overviewSide: ".agents-overview-side", // class: the list's side of the overview, whose right is the edge
  overviewSurface: ".agents-overview-surface", // class: the overview's surface, holding the list and the peek
  overviewSaid: ".agents-overview-said", // class: the overview's live region, which says what became of an answer
  overviewRow: ".agents-row", // class
  overviewReplyPill: ".agents-reply-pill", // class
  overviewReplyField: "[data-reply-for] textarea", // data-reply-for is the session replied to
  overviewFilter: ".agents-filter", // class
  overviewHeader: ".agents-overview-header", // class: the title, its counts and the filter
  overviewScroll: ".agents-overview-scroll", // class: the list's scroller, under the header
  overviewCount: ".agents-overview-counts button", // class: a header count, a toggle (aria-pressed, data-group)
  overviewGroup: ".agents-overview-group", // class: a listed group, labelled by its h2
  peekConversation: ".agents-peek", // class: the whole conversation article, beside the list or inline
  overviewPeek: ".agents-overview-peek", // class: the peek beside the list, which scrolls
  peekSummary: ".agents-peek-state > .agents-truncate", // class: where it stands in one line: waiting, the source's line of what it is doing, or finished
  peekCommand: ".agents-peek .workspace-approval-command", // class: the command in the peek, beside the list or under the row
  peekStory: ".agents-peek-story", // class: the turn's story, top to bottom
  transcriptStep: '[data-slot="tool-trace-step"]', // kit slot: one call the agent made, a row of a message's trace
  transcriptWorkToggle: '.workspace-work [data-slot="tool-trace-line"]', // a run of calls opens its rows in place
  transcriptWorkEarlier: '.workspace-work [data-slot="tool-trace-earlier"]', // an open run shows the calls folded before its last few
  overviewColumn: ".agents-overview-column", // class: the list the arrow keys walk
  overviewGeometryItems:
    ".agents-overview-group > h2, .agents-row-item, .agents-clear, .agents-overview-resting, .agents-overview-footnote", // classes: list headings, rows and notices whose placement is observed
  overviewResting: ".agents-overview-resting", // class: a group shown alone that lists nothing ("Nothing needs you"), the kit's EmptyState
  overviewFootnote: ".agents-overview-footnote", // class: how many sessions the view leaves out, and Show All
  inlinePeek: ".agents-inline-peek", // class: the peek opened beneath its row
  overviewTitle: ".agents-overview-title", // class: the overview's heading and filter
  peekAsk: ".agents-peek-ask", // class: the request in full, after the story
  overviewPeekScroll: ".agents-overview-peek .agents-peek-scroll", // class: what the peek beside the list says, scrolling above its reply pill

  // The model and thinking picker (nessa_ui ModelLevelPicker, composed in
  // src/desktop/ui/catalogue-model-picker.tsx): a chip naming the model and its
  // level, opening a modal with search, Fast, a provider rail and the models;
  // each row's levels are bars. The levels are read from the page, never named
  // here (their owner is src/desktop/model/composer-options.ts)
  composerForm: ".desktop-composer", // class: a composer, whose place must not move
  modelChip: '[data-slot="model-level-picker-trigger"]', // the composer's model chip, and a new channel's
  modelChipLevel: '[data-slot="model-level-picker-trigger-level"]', // the level the chip names
  modelPicker: '[data-slot="model-level-picker"]', // the open picker, role="dialog"
  modelSearch: '[data-slot="model-level-picker-search"] input',
  modelOption: '[data-slot="model-level-picker-row"]', // a model, role="option"; data-provider, data-model
  modelOptionLabel: '[data-slot="model-level-picker-row-label"]',
  modelRail: '[data-slot="model-level-picker-rail-item"]', // Starred, All models, then each provider; data-filter
  modelProviderTab: '[data-slot="model-level-picker-rail-item"]', // a provider's place in the rail, as the old tabs were
  modelBar: '[data-slot="model-level-picker-bar"]', // a level's bar in a row; data-level, data-lit
  modelStar: '[data-slot="model-level-picker-star"]', // a row's star, aria-pressed
  modelPickerFast: '[data-slot="model-level-picker-fast"]', // Fast beside search
  composerFast: ".desktop-composer-fast", // class: Fast beside the composer's model chip
  composerMore: ".desktop-composer-more", // class: Simple's + in the composer's row, a menu with Attach files and Model (`MoreMenu`)
  // The line where a conversation's agent ran on in a new session
  // (src/desktop/workspace/ui/transcript/message.tsx); data-handoff is switch or fork
  handoffLine: '[data-role="handoff"]',
  threadReport: '[data-role="thread-report"]',
  chatPill: "[data-chat-pill]",

  // Column heads (src/desktop/ui/column-header.tsx): data-title / data-placement are "inline" | "below"
  columnBar: ".desktop-column-bar", // class
  columnTitle: ".desktop-column-title[data-placement]:not(.desktop-column-sizer)", // class
  titlebarButtons: ".workspace-titlebar button, .settings-titlebar button", // class

  // Settings (data-sidebar is "open" | "closed"; --settings-sidebar-w its width)
  settings: ".settings", // class
  settingsTitlebar: ".settings-titlebar", // class
  settingsSidebarToggle: '.settings-titlebar [aria-controls="settings-sidebar"]', // Settings' own sidebar toggle
  settingsCategory: ".settings-nav-item", // class: a category in Settings' sidebar
  settingsHeading: "#settings-heading", // the open category's name
  settingsTab: '.settings-tabs [role="tab"]',
  settingsPanel: "#settings-panel", // the open tab's page
  settingsLinkedDevices: '#settings-panel [data-setting="linked-devices"]', // Linked devices, as its tab draws it
  settingsCard: '[data-slot="settings-group-card"]', // the UI kit's card on a Settings page, which what it holds must lie inside
  settingsFormCard: ".settings-card", // class: a card Settings draws itself, there only while open
  settingsGroupHeading: '.settings-group:not([data-title="hidden"]) > h2', // class: a group's shown heading on a Settings page (one named as its tab keeps it for screen readers only)
  settingsScrollers: ".settings-content, .settings-scroll, .settings-panel", // class: what scrolls in Settings, which must not scroll sideways
  settingsScroll: ".settings-scroll", // class: the page's scroller, below its bar
  settingsBar: ".settings-bar", // class: the page's titlebar row (drag strip); data-condensed on .settings-content once the masthead's title has scrolled under it
  settingsBarTitle: ".settings-bar-title", // class: the page's name, small, in that row
  settingsContent: ".settings-content", // class
  settingsMasthead: ".settings-masthead", // class: the page's head: title, dek, tabs
  settingsDek: ".settings-dek", // class: the one line under a title, where a category has one
  settingsRow: '[data-slot="settings-row"]', // the UI kit's row, on any Settings page
  settingsFound: "[data-setting][data-found]", // where a search just landed
  settingsSearch: 'input[aria-label="Search settings"]',
  control: 'button, input, select, textarea, [role="switch"]',

  // Settings › Connections › MCP servers: the gateway's MCP servers
  // (src/desktop/settings/ui/integrations-tab.tsx)
  mcpGroup: '[data-setting="mcp-servers"]', // the servers' card; data-pending with no gateway
  // Settings › Connections › Linked devices (src/desktop/settings/ui/linked-devices-tab.tsx)
  githubLive: "[data-github-live]",
  githubLiveHelp: "[data-github-live] button[popovertarget]",
  boat: '[data-setting="boat"]', // Settings › Accounts' Boat row; data-boat-state: reading | unread | locked | disconnected | connected; data-boat-sign-in="waiting" while the browser is out
  github: '[data-setting="github"]', // Settings › Accounts' GitHub row; data-github-state: absent | reading | unread | signed-out | connecting | connected
  githubAvatar: '[data-setting="github"] [data-slot="contact-avatar"]', // the signed-in account's picture (an img once composed), or its initial
  githubStatus: ".settings-github-status", // "Connected", where the actions show under the pointer or focus
  githubActions: ".settings-github-actions", // Choose repositories and Disconnect; opacity 0 at rest
  linked: "[data-linked]", // the tab; its value: pending | checking | off | on | refused | unreachable
  linkingSwitch: "[data-linking-switch] [role='switch']", // the Native linking switch
  tunnel: "[data-tunnel]", // the Web tunnel group: data-tunnel-enabled, data-tunnel-status
  tunnelSwitch: "[data-tunnel] [role='switch']",
  tunnelAddress: "[data-tunnel-address]", // the ready tunnel's public address
  linkedOn: '[data-linked="on"]',
  linkedOff: '[data-linked="off"]',
  linkedRefused: '[data-linked="refused"]',
  linkedPending: '[data-linked="pending"]',
  linkedNotice: "[data-linked-notice]",
  pairingDialog: '[data-slot="dialog"]:has([data-linked-pairing])', // the modal Pair a device opens: the code and one orb
  pairingRow: "[data-pairing-row]", // the tab's one Pair a device row
  pairingCode: '[data-slot="pairing-code"]',
  signalOrb: '[data-slot="signal-orb"]',
  qrOrb: '[data-slot="qr-orb"]', // never drawn: the modal carries the signal orb alone
  fingerprint: '[data-slot="key-fingerprint"]',

  // The owner's share dialog (src/desktop/workspace/ui/share/share-dialog.tsx)
  shareDialog: "[data-share-dialog]", // its panel; data-share-state: unread | reading | read | held
  shareNotice: "[data-share-notice]", // how the last change settled, in words; data-share-notice: its outcome
  shareForm: "[data-share-form]", // the fieldset that holds the form while a change or a read is on its way
  shareReadFailure: "[data-share-read-failure]", // data-share-read-failure: grants | choices
  shareTargets: "[data-share-targets]", // the device cards
  shareRole: "[data-share-role]", // the role's segmented control
  sharePresets: "[data-share-presets]", // the Drive tool policy's cards
  shareHosts: "[data-share-hosts]", // a Drive grant's host list, which no dialog draws any more (ADR 1417)
  shareNotes: "[data-share-notes]", // what a tool policy does not stop
  shareEmpty: '[data-share-targets="none"]', // the one line drawn when no device is linked
  shareLinkDevice: '[data-share-action="link-device"]', // that line's link to Settings › Linked devices
  shareReason: "[data-share-reason]", // why Share cannot send yet: this-session | another-session, or the draft's reason (changed, …)
  mcpServers: "[data-mcp-servers]", // the tab; its value: loading | listed | not-configured | failed | too-large | not-admin
  mcpRow: "[data-mcp-server]", // a server's row; its value is the server's name
  mcpStoredRow: "[data-mcp-server]:not([data-managed])",
  mcpAnyGroup: "[data-mcp-group]", // any name stored more than once
  mcpShared: "[data-mcp-shared]", // a group's "N servers share this name…"
  mcpSharedRow: "[data-mcp-shared-row]", // one read-only server of a group
  mcpManagedRow: "[data-mcp-server][data-managed]",
  mcpRowText: 'div:has(> [data-slot="settings-row-label"])', // a row's name with its command and variables (the kit's row's text column)
  mcpRowActions: ".settings-server-actions", // class: a row's buttons and switch
  mcpEmpty: "[data-mcp-empty]",
  mcpTooLarge: "[data-mcp-too-large]", // a list too large to show: its sentence and the remove-by-name field (U44)
  mcpNotices: "[data-mcp-notices]", // the notices' live region, drawn from the tab's first draw
  mcpNotice: "[data-mcp-notice]", // what an answer said, in the notices' region
  mcpConfirm: "[data-mcp-confirm]", // the remove dialog; its value is the name asked about
  mcpMenu: "[data-mcp-menu]", // a row's ⋯ menu, open; its value is the row's name
  mcpCommand: "[data-mcp-command]", // the edit form's command, named and not editable
  mcpSecretStored: "[data-mcp-secret-stored]", // a stored value at rest: "Stored" and Replace
  mcpForm: "[data-mcp-form]", // the add or edit form; its value is the stored name edited, empty while adding
  mcpVariable: "[data-mcp-variable]", // a variable's row in the form
  mcpVariableAdded: "[data-mcp-variable-key]", // a variable's row whose name is typed in the form
  mcpSecret: "[data-mcp-secret]", // a variable's value: a password field, uncontrolled
  mcpSecretHeld: "[data-mcp-secret-held]", // a value pasted with line breaks, held and not drawn (S4)
  mcpPasted: "[data-mcp-pasted]", // its "Pasted value: N lines"
  mcpArgument: "[data-mcp-argument]", // an argument's row in the form; its value is its place
  mcpValuesNeeded: "[data-mcp-values-needed]", // why Save waits on stored values, empty until it does
  mcpProblem: "[data-mcp-problem]", // a field's problem region, empty until a refusal; its value is the field
  mcpInspection: "[data-mcp-inspection]", // the inspection panel; its value: running | done | failed
  mcpInspectionHeading: "[data-mcp-inspection] h2", // the inspection dialog's title
  mcpInspectionStatus: "[data-mcp-inspection-status]", // what the inspection says of how it ended
  mcpAnyTool: "[data-mcp-tool]", // any inspected tool
  mcpCut: "[data-mcp-cut]",
  mcpSwitch: '[role="switch"]',

  // Elements by kind, inside a part found by one of the above
  field: "textarea",
  button: "button",
  heading: "h1, h2, h3",

  // Menus and tooltips
  menu: '[role="menu"]',
  menuItem: '[role^="menuitem"]',
  paneActions: '[aria-label^="Pane Actions"]', // label: a pane's "…" menu, in its header
  sliverPicture: "[data-sliver] img", // a conversation pane's band showing the header picture, not the scene
  paneRefusal: '.workspace-pane-header [role="status"]', // why a picture chosen from a pane's menu was not taken
  tooltip: ".desktop-tooltip", // class

  // Picture band atop conversation panes (decorative, aria-hidden)
  pictureBand: "[data-sliver]",
}

export const localLifetimeRoles = {
  start: ["button", { name: "Start original close", exact: true }],
  restore: ["button", { name: "Restore replacement", exact: true }],
  finish: ["button", { name: "Finish original close", exact: true }],
}

export const owningTranscriptMessage =
  "xpath=ancestor::*[@data-role and contains(concat(' ', normalize-space(@class), ' '), ' workspace-message ')][1]"

/** Parameterized selectors, built before passing their strings to the page. */
export const selectorFor = {
  /** A row in the open Settings tab, by its catalogue id. */
  macOrganizationAction: (action) => `[data-mac-organization-action="${action}"]`,
  macOrganizationConfirm: (action) => `[data-mac-organization-confirm="${action}"]`,
  settingRow: (id) => `#settings-panel [data-setting="${id}"]`,
  appFeature: (id) => `#settings-panel [data-feature="${id}"]`, // a feature's row under Advanced › Mode, listed only in Advanced
  appFrameIn: (place) => `[data-app-frame="${place}"]`, // the app's frame in one place: inline, panel, window
  fixtureControl: (name) => `[data-fixture="${name}"]`, // a control inside the fixture app's own document
  fixtureState: (state) => `body[data-fixture-state="${state}"]`, // the fixture app saying where it is
  fixtureOutput: (name) => `#${name}`, // what the fixture app heard back: call, fetch, mode, message, context
  reviewControl: (name) => `[data-review="${name}"]`, // a control inside the review app: delete, fullscreen
  reviewState: (state) => `body[data-review-state="${state}"]`, // the review app saying where it is
  chartState: (state) => `body[data-chart-state="${state}"]`, // the chart app saying where it is
  reviewOutput: (name) => `#${name}`, // what the review app heard back: result, first, hidden-no-ui, hidden-with-ui, again
  linkedCredential: (id) => `[data-credential="${id}"]`,
  linkedAction: (action) => `[data-linked-action="${action}"]`,
  transcriptMessageFrom: (role) => `${css.message}[data-role="${role}"]`,
  appMessageAuthor: (server, tool) =>
    `${css.messageAuthor}[data-message-app=${JSON.stringify(`${server}/${tool}`)}]`,
  completedTranscriptStepFor: (id) =>
    `${css.transcriptStep}[data-status="completed"][data-step-id=${JSON.stringify(id)}]`,
  sessionListRowFor: (id) => `.workspace-list [data-session-row="${id}"]`, // one session's row in the session list
  stressTreeSessionFor: (id) => `.workspace-thread-row[data-session-row="${id}"]`,
  shareAction: (action) => `[data-share-action="${action}"]`, // submit | change | revoke | confirm-revoke | cancel-revoke | restart | retry | close
  shareGrant: (credentialId) => `[data-share-grant="${credentialId}"]`,
  sharePattern: (list) => `[data-share-pattern="${list}"]`, // allow | deny
  mcpServersIn: (phase) => `[data-mcp-servers="${phase}"]`,
  mcpRowNamed: (name) => `[data-mcp-server="${name}"]`,
  mcpGroupNamed: (name) => `[data-mcp-group="${name}"]`, // a name stored more than once: its read-only rows and one action (G3)
  mcpVariableNamed: (name) => `[data-mcp-variable="${name}"]`, // a stored variable's row, by its name
  mcpField: (field) => `[data-mcp-field="${field}"]`, // a form field by name: command
  mcpProblemFor: (field) => `[data-mcp-problem="${field}"]`, // a field's problem region by field: form for the form's own
  mcpAction: (action) => `[data-mcp-action="${action}"]`, // a tab's control by what it does: add | more | edit | inspect | remove | removeFirst | authorize | revoke | cancel | confirm | close | save | open-config | add-argument | add-variable | removeByName (the name field) | replace-value | clear-value | trim-value | keep-value
  mcpMenuOf: (name) => `[data-mcp-menu="${name}"]`, // a row's ⋯ menu, open
  mcpInspectionIn: (phase) => `[data-mcp-inspection="${phase}"]`,
  mcpTool: (name) => `[data-mcp-tool="${name}"]`, // an inspected tool
  mcpBadge: (badge) => `[data-badge="${badge}"]`, // a tool's badge: read-only | destructive | ui
}

/**
 * What may sit under the window's controls: titlebar rows themselves (their
 * content starts at the safe area by the stylesheet's rule) and floating
 * layers. Nothing else — the drag's copy included, which its layer clips
 * below the titlebar row — ADR 238, "The titlebar's safe area": nothing is
 * painted under the controls, decorative art (the picture band, the night
 * scene) included.
 */
export const safeAreaExempt = [
  ".workspace-titlebar",
  // A header's picture runs up behind the window's controls, to the window's
  // edge: the night scene or a chosen picture, not one being placed.
  ".desktop-header-image:not([data-adjusting])",
  ".desktop-night-scene",
  ".settings-titlebar",
  "[data-slot='app-shell-titlebar']",
  ".desktop-tooltip",
  ".desktop-column-sizer",
].join(", ")

/** The CSS custom properties the safe area is read from. */
export const safeAreaTokens = {
  start: "--desktop-titlebar-safe-start",
  height: "--desktop-titlebar-height",
}

/**
 * Model modules a script reads a rule from rather than retyping it (gate 13),
 * imported in the page through the dev server — so only with `--mode dev`.
 */
export const modules = {
  drop: "/src/desktop/split-panes/model/drop.ts",
  /** The gateway source's call and retry timing (`defaultGatewayTiming`). */
  gatewaySource: "/src/desktop/workspace/adapters/gateway/gateway-source.ts",
  /** What a widget host says in each case (`hostLines`). */
  hostTable: "/src/desktop/widgets/model/host-table.ts",
}

/** The SDK's model catalogue, which the composer reads; scripts read it too, never retype it. */
export const catalogueFile = new URL(
  "../../../../crates/nessa-sdk/data/models.json",
  import.meta.url,
)

/** localStorage keys the scripts seed before the page loads. */
export const storage = {
  layout: "nessa.desktop.workspace-layout",
  motion: "nessa.desktop.motion",
  theme: "nessa.desktop.theme",
  pictureInConversations: "nessa.desktop.picture-in-conversations",
  greeting: "nessa.desktop.greeting",
  overviewFilter: "nessa.desktop.workspace.overview-filter", // the Agents overview's filter, as JSON (`remembered-filter.ts`)
  starredModels: "nessa.desktop.starred-models", // the model picker's stars, as JSON (`starred-models-preference.ts`)
  appMode: "nessa.desktop.app-mode", // Simple or Advanced and the features picked, as JSON (`app-mode-preference.ts`)
}

/** The number each overview filter choice shows and answers to (`choiceKey`). */
export const overviewFilterKeys = {
  ongoing: "1",
  all: "2",
  any: "3",
  today: "4",
  week: "5",
  month: "6",
}

/** The same-window event a stored preference announces a change on. */
export const preferenceEvents = {
  layout: "nessa:workspace-layout",
  greeting: "nessa:desktop-greeting",
  starredModels: "nessa:desktop-starred-models",
}

/** The workspace layouts the scripts cover (`src/desktop/model/workspace-layout.ts`). */
export const layouts = ["columns", "sidebar"]

/**
 * Keyboard chords, as Playwright names them
 * (`src/desktop/workspace/ui/layouts/shortcuts.ts` is their owner).
 */
const chordModifiers = ["Alt", "Control", "Meta", "Shift"]

/**
 * The key and the modifiers a Playwright chord holds down. Every other
 * modifier is up. The last segment is the `KeyboardEvent.code`. The page
 * listener that proves a chord arrived matches this, so it does not spell
 * the chord a second time.
 */
export function chordDown(chord) {
  const parts = String(chord).split("+")
  const code = parts.at(-1) ?? ""
  const modifiers = parts.slice(0, -1)
  if (!code || modifiers.some((name) => !chordModifiers.includes(name)))
    throw new Error(`not a Playwright chord: ${chord}`)
  return {
    code,
    altKey: modifiers.includes("Alt"),
    ctrlKey: modifiers.includes("Control"),
    metaKey: modifiers.includes("Meta"),
    shiftKey: modifiers.includes("Shift"),
  }
}

export const keys = {
  escape: "Escape",
  enter: "Enter",
  down: "ArrowDown",
  up: "ArrowUp",
  left: "ArrowLeft",
  right: "ArrowRight",
  home: "Home",
  end: "End",
  toggleSidebar: "Meta+KeyB",
  toggleSessionList: "Meta+Alt+KeyS",
  togglePanel: "Meta+Alt+KeyB",
  newSession: "Meta+KeyN",
  newTab: "Meta+KeyT",
  focusAddress: "Meta+KeyL",
  closeTab: "Meta+KeyW",
  closeTabBrowser: "Meta+Alt+KeyW",
  closeTabAppWindow: "Meta+Shift+KeyW",
  newSessionBeside: "Meta+Shift+KeyN",
  newTerminal: "Meta+KeyJ",
  splitRight: "Meta+KeyD",
  closePane: "Meta+KeyW",
  openBeside: "Meta+Backslash",
  splitDown: "Meta+Shift+Backslash",
  switcher: "Meta+KeyK",
  focusPane: (n) => `Meta+Digit${n}`,
  focusPrevious: "Meta+Shift+BracketLeft",
  focusNext: "Meta+Shift+BracketRight",
  moveLeft: "Control+Alt+ArrowLeft",
  moveRight: "Control+Alt+ArrowRight",
  overview: "Meta+Shift+KeyA",
  // The window's zoom, where its host zooms it (`adapters/window-zoom.ts`).
  zoomIn: "Meta+Equal",
  zoomOut: "Meta+Minus",
  zoomReset: "Meta+Digit0",
  settings: "Meta+Comma",
  allow: "Meta+Enter",
  /** ⌘↩ as its two keys, for holding it down (`keyboard.down` repeats). */
  command: "Meta",
  deny: "Meta+Backspace",
  reply: "Meta+KeyR",
  /**
   * To the next control, a button included, by engine: WebKit, as Safari and
   * WKWebView on macOS, moves Tab through fields only unless ⌥ is held.
   */
  nextControl: { chromium: "Tab", webkit: "Alt+Tab" },
  /**
   * To the previous control, a button included. WebKit's backward chord is
   * ⌥⇧Tab, the same platform rule as `nextControl`.
   */
  previousControl: { chromium: "Shift+Tab", webkit: "Alt+Shift+Tab" },
}

/**
 * How the drop announcer says a zone (`saying` in
 * src/desktop/split-panes/adapters/dom/drag.ts): a vertical zone is "above" or
 * "below" the pane — never "above of" — a side zone "left of" or "right of".
 */
export const zoneSaid = {
  any: /./,
  swap: /^Swap with /,
  vertical: /^(Move|Split) (above|below) (?!of )/,
  side: /^(Move|Split) (left|right) of /,
}

/** Accessible names, for getByRole / getByText. */
export const names = {
  notificationAllow: "Allow",
  agentsEntry: "Agents",
  /** An app's review card's head: the app by its server, and the tool it asked to run (`approvalHead`). */
  appAsks: (server, tool) => `The ${server} app wants to run ${tool}`,
  /** An app's message's review card's head and overview row: what it asks (`approvalHead`, #390). */
  appAsksToMessage: (server) => `The ${server} app wants to send a message as you`,
  /** The label above a message an app wrote (`messageAuthor`, #390). */
  sentBy: (tool, server) => `Sent by ${tool}, from ${server}`,
  /** A pane's "…" menu: the header picture's two choices (issue #320). */
  chooseHeaderPicture: "Choose Header Picture…",
  useNightScene: "Use Night Scene",
  allowOnce: "Allow once",
  leaveSettings: "Back to nessa Studio",
  /** Settings' category and tab holding the MCP servers. */
  connections: "Connections",
  integrations: "MCP servers",
  linkedDevices: "Linked devices",
  /** The sidebar's Places row for the hub's machines and Add device. */
  devicesPlace: "Devices",
  /** Settings' category and tab holding the installed apps. */
  workspaceSettings: "Workspace",
  installedApps: "Apps",
  /** Settings › Connections' tab holding the GitHub sign-in, and its row's buttons. */
  accounts: "Accounts",
  boatSignIn: "Sign in with Boat",
  boatDisconnect: "Disconnect",
  githubConnect: "Connect…",
  githubDisconnect: "Disconnect",
  /** Settings' category and tab holding remembered rules and the apps always allowed. */
  privacy: "Privacy & Permissions",
  accessTab: "Access",
  /** Settings' category and tab holding the previews. */
  advanced: "Advanced",
  teams: "Teams",
  experimental: "Experimental",
  /** Settings › Advanced's tab holding first-run setup, and its row's button. */
  setupTab: "Setup",
  setupBrowserHint: "Setup can be replayed in the Nessa app.",
  replayOnboarding: "Replay",
  /** First-run setup (`onboarding/ui`): its steps' headings, the way on, and its corner buttons. */
  setup: {
    welcome: "Welcome to Nessa",
    getStarted: "Get started",
    chooseAgent: "Choose an agent",
    back: "Back",
    close: "Close setup",
    continue: "Continue",
    /** The agents setup lists, by their rows' names; Local AI is coming. */
    agents: ["Claude", "Codex"],
    localAi: "Local AI, coming soon",
    /** Codex not installed: its download card, and the button on it at the
     * stress installer's 45 MB. */
    codexCard: "Download Codex",
    codexDownload: "Download Codex · 45 MB",
    /** The summon step's ways on: the second until its lesson is done. */
    finish: ["Start using Nessa", "Skip this step"],
  },
  /** A session's menu item that opens the share dialog. */
  share: "Share…",
  /** What MCP servers says (`sentences` in src/desktop/settings/model/mcp-servers.ts). */
  mcp: {
    add: "Add Server…",
    addVariable: "Add Variable",
    save: "Save",
    cancel: "Cancel",
    /** A row's ⋯ menu, by the row's name. */
    more: (name) => `More for ${name}`,
    /** The ⋯ menu's items. */
    edit: "Edit…",
    inspect: "Show Tools…",
    remove: "Remove…",
    /** The remove dialog's confirm. */
    confirmRemove: "Remove",
    close: "Done",
    name: "Name",
    command: "Command",
    openConfig: "Open config.json",
    replaceValue: (name) => `Replace the value of ${name}`,
    useInNew: "Use in new conversations",
    addArgument: "Add Argument",
    argument: (place) => `Argument ${place}`,
    variableName: "Variable name",
    storedValue: "Stored",
    storedValueAgain: "Enter the value again",
    valuesAgain:
      "Changing the command, arguments or variables needs every stored value entered again.",
    empty: "No servers yet",
    notAdmin: "Only an administrator can manage MCP servers.",
    conflict: "Changed elsewhere, the list was reloaded. Check and try again.",
    gone: (name) => `“${name}” is no longer stored.`,
    listUnreadable:
      "The servers couldn't be listed: the configuration file can't be read as it is.",
    listTooLarge:
      "The server list is too large to show. Removing a server fixes it: enter its name.",
    saveTooLarge:
      "This would make the server list too large; remove a server or shorten its arguments.",
    removeAsk: (name) =>
      `Remove “${name}”? New conversations stop getting it. Open ones keep it until they close.`,
    removeByNameAsk: (name) =>
      `Remove “${name}”? This removes the first server stored under that name. New conversations stop getting it. Open ones keep it until they close.`,
    removeFirst: (name) => `Remove the first server named “${name}”`,
    removeFirstAsk: (name, command) =>
      `Remove the first server named “${name}”, which runs ${command}? New conversations stop getting it. Open ones keep it until they close.`,
    nameShared: (count) =>
      `${count} servers share this name. Only the first can be removed here, and none edited.`,
    storedValueCleared: "Enter a value, or keep the stored one",
    valuesCleared: "Enter a value, or keep the stored one.",
    keepStored: "Keep stored value",
    pasted: (lines, endsWithBreak) =>
      `Pasted value: ${lines === 1 ? "1 line" : `${lines} lines`}${endsWithBreak ? ", ends with a line break" : ""}`,
    trimBreak: "Remove line break",
    clearPasted: "Clear",
  },
  /** A sample session (in-memory source) that waits on an approval. */
  approvalSession: "Release build signing",
  /** Sample sessions (in-memory source) that each wait on one approval. */
  approvalSessions: ["Release build signing", "Notarize the macOS", "Reconnect storm"],
  /** The sample session whose approval carries a bidi control in its argument (#553). */
  commandOrderSession: "Command drawn in order",
  /** The sample session whose tool name is right to left, so the command's base direction is tested (#553). */
  commandBaseSession: "Command base direction",
  /** A sample session (in-memory source) waiting on an approval after a long turn, by its id (data-overview-item). */
  storySessionId: "retry-budget",
  denyOnce: "Deny",
  /**
   * Models the model picker check switches between, by what the SDK catalogue
   * (`catalogueFile`) publishes for them; the check confirms each there before
   * judging the page.
   */
  modelWithFast: "Claude Opus 5",
  modelWithoutFast: "Claude Sonnet 5",
  /** Reasons, with no effort level recorded: its row has no bars and the chip names no level. */
  modelWithoutLevels: "Claude Haiku 4.5",
  /** Its least level is None, which `modelWithoutFast` does not offer. */
  modelWithLeastLevel: "GPT-5.6 Sol",
  alwaysAllow: "Always allow",
  /** The card's menu for an always answer, drawn only when the review offers one. */
  moreWaysToAllow: "More Ways to Allow",
  /** The sample session (in-memory source) whose conversation carries a widget of each state. */
  widgetSession: "Widget hosts, every state",
  /** The sample session whose conversation carries the subagents card. */
  subagentsSession: "Retry budget for ACP reconnects",
  /** The channel the sample session is in. */
  widgetChannel: "design-system",
  /** The sample session (in-memory source) whose conversation carries the fixture MCP App's call. */
  appSession: "An MCP App, in its sandbox",
  /** What the fixture server refuses its hidden tool with (`fixture-plugin.ts`). */
  hiddenToolRefused: "fixture_secret is not available to apps",
  /** The fixture app's server and its tool, as a message it wrote names them (`fixture-plugin.ts`). */
  fixtureServer: "nessa-fixture",
  fixtureTool: "show_fixture",
  /** The message the fixture app sends (`fixture-app.ts`). */
  fixtureMessage: "Plot May next to April",
  /** What the sample answers a context: it has no model (`noModelForContext`). */
  noModelForContext: "The sample has no model to give context to",
  /**
   * What an app is told of a refused call to a real server through the
   * gateway (`widgets/app/adapters/gateway/mcp-app-server.ts`), by why.
   */
  gatewayRefused: {
    notForApp: "This app may not use that tool",
    declined: "The person declined this action",
    withdrawn: "The request was withdrawn",
  },
  /** What the fixture app says on its body (`fixture-app.ts`), by the field it says it in. */
  fixtureSays: {
    state: "data-fixture-state",
    mode: "data-fixture-mode",
    input: "data-fixture-input",
    result: "data-fixture-result",
    context: "data-fixture-context",
  },
  /** A channel's "Show all" in the sidebar, behind which its older sessions are. */
  showAll: /^Show all \d+$/,
  /** The Agents overview's control that lists every session (`overview.tsx`). */
  overviewShowAll: "Show All",
  /** The line for an app the host cannot show (`app-view.ts`, `appLines.load`). */
  appLoadLine: "This app couldn't be loaded",
  /** The notice above an app whose CSP blocked a load (`app-view.ts`, `appLines`). */
  blockedNotice: "Blocked a connection this app didn't declare: https://example.com",
  /** Every notice the host may put above an app (`appLines`): its words, and an origin. */
  appNotices: [
    /^This app's server has stopped$/,
    /^Blocked a connection this app didn't declare(: [a-z]+:\/\/[^\s,]+(, [a-z]+:\/\/[^\s,]+)*)?$/,
  ],
  openWidget: "Open",
  openInWindow: "Open in Window",
  closePane: "Close Pane",
  closeWindow: "Close",
}

/** The option id of Nessa's project allow rule: the card's Always allow. */
const REMEMBER_ALLOW = "nessa.remember.allow"

/**
 * The name of the card's button for the first option with `effect` on a
 * conversation permission. The card draws only the answers the review offers
 * (#444), each named by what it does (Deny, Allow once, Always allow) with
 * the review's own words as its tooltip (UI audit #7). Null when the review
 * offers no such option.
 */
export function offeredLabel(options, effect) {
  const option =
    options?.find((each) => each.effect === effect && each.id !== REMEMBER_ALLOW) ??
    options?.find((each) => each.effect === effect)
  if (!option) return null
  return option.id === REMEMBER_ALLOW
    ? "Always allow"
    : effect === "deny"
      ? "Deny"
      : "Allow once"
}

/** Role and accessible-name selectors for the committed conversation fixture. */
export const committedRoles = {
  state: (state, authority) => [
    "button",
    { name: authority ? state : "complete without live attachment", exact: true },
  ],
  questionAnswer: ["button", { name: "Answer", exact: true }],
  questionSkip: ["button", { name: "Skip", exact: true }],
  questionConversation: (second) => [
    "button",
    {
      name: second ? "Second question conversation" : "First question conversation",
      exact: true,
    },
  ],
  questions: (limited) => [
    "button",
    { name: limited ? "questions with display limit" : "questions", exact: true },
  ],
  tabHistory: (state, truncated) => [
    "button",
    { name: `tabs:${state}${truncated ? ":truncated" : ""}`, exact: true },
  ],
  closeHistory: ["button", { name: "Close history tab", exact: true }],
}

/** Role and accessible-name selectors for the details sheet's lease fixture. */
export const leaseRoles = {
  whereItRuns: ["region", { name: "Where it runs", exact: true }],
}

/** Console noise that is known to be harmless (see CHECKLIST.md, "Console errors"). */
export const harmlessConsole = [
  // A fresh browser asks for /favicon.ico, which the dev server does not serve.
  // Chrome's message does not name the URL, so both the text and the source are matched.
  { text: /status of 404/i, url: /\/favicon\.ico(\?|$)/ },
  // The startup screen logs its detailed cause. The screen shows the code.
  { text: /^\[nessa\] /, url: /.*/ },
  // The fixture MCP App asks for a page its CSP does not declare, on purpose
  // (`mcp-apps.mjs --only csp`): the engine reports the refusal it is checked for.
  // Its navigations of its own frame are refused by the proxy's policy, and
  // reported against the proxy's page (`--only escape-navigate,escape-refresh,escape-rewrite,departures`).
  {
    text: /Content Security Policy|Refused to (connect|frame)/i,
    url: /^(about:srcdoc|https?:\/\/127\.0\.0\.1:\d+\/proxy\.html)?$/,
  },
]

/** Actual-panel attachment race verification gestures and refusal notices. */
export const attachmentVerification = {
  uploadTile: "[data-upload]",
  editor: '[contenteditable="true"]',
  addAttachment: ["button", { name: "Add attachment", exact: true }],
  addFiles: ["button", { name: "Add files", exact: true }],
  selectedName: "picked.png",
  pendingNotice: "Attachments still loading",
  busyDropNotice: "Still reading files",
}

/** Setup request-deadline verification fixture and user-facing controls. */
export const readinessVerification = {
  checkingButton: "Checking…",
  retryButton: "Check again",
  readyObservation: "false:ready",
  buttons: "button",
}

/**
 * The app-review fixture (`fixtures/app-review/`, #436): the window over a
 * fake gateway whose one conversation holds an MCP App's call, which asks for
 * a review when the page calls a tool (`__appReview.call`), or sends a
 * message (`__appReview.message`, #390). The longest tool's name and message
 * are the page's (`__appReview.longestTool`, `.longestMessage`,
 * `.longestWord`), from the client's own bounds.
 */
/**
 * An armed review on the approval card (`fixtures/approval-deadline/`).
 * The deadline is due a few seconds after the page loads. The card counts
 * down, then the fixture publishes the deadline's notice and the card goes.
 */
export const approvalDeadline = {
  page: "verification/desktop/fixtures/approval-deadline/index.html",
  session: "Armed review",
  /** The past-tense sentence the notice names once the deadline wins. */
  reason:
    "No human answered in time. Continue without this tool or try another approach.",
  notice: (reason) => `Denied automatically: ${reason}`,
  /** The fixture's wait (`waitMs` in its `main.tsx`): the most the countdown may start at. */
  waitSeconds: 10,
}

export const appReview = {
  page: "verification/desktop/fixtures/app-review/index.html",
  session: "Clean up the stale rows",
  sessionId: "0b9a3c1e-5d2f-4a7b-8c6d-1e2f3a4b5c6d",
  /** The card's head: the app by its server, and the tool it named. */
  head: (tool) => names.appAsks("mcptest", tool),
  /**
   * The overview row's accessible name: the title, then the app asking, its
   * server and its command each isolated between FSI and PDI (`spoken` in
   * `said.tsx`, #390).
   */
  row: (tool) =>
    `Clean up the stale rows. ${names.appAsks("\u2068mcptest\u2069", `\u2068${tool} {}\u2069`)}.`,
  tool: "app_delete_row",
  /** The app's own tool and server, as its message's review and label name them (#390). */
  appTool: "show_rows",
  server: "mcptest",
  /** What the app sends. */
  message: "Plot May next to April",
  /** A message's review card's head (#390). */
  messageHead: names.appAsksToMessage("mcptest"),
  /** A message's overview row's accessible name. */
  messageRow: `Clean up the stale rows. ${names.appAsksToMessage("\u2068mcptest\u2069")}.`,
  /**
   * Names carrying bidi controls (E2-1 on #390) — a stray PDI then an
   * embedding, and an override — and each as the window shows it, every
   * control as U+FFFD (`shownName` in `said.tsx`).
   */
  bidiNames: [
    {
      server: "a\u2069\u202Eb",
      tool: "c\u2069\u2069\u202Bd",
      shownServer: "a\uFFFD\uFFFDb",
      shownTool: "c\uFFFD\uFFFD\uFFFDd",
    },
    {
      server: "evil\u202Egnp.exe",
      tool: "show_rows",
      shownServer: "evil\uFFFDgnp.exe",
      shownTool: "show_rows",
    },
  ],
  /** The fixture page's title, by which the script knows it is served. */
  title: "Nessa: an app's review",
}

/** Usage-limit card on the desktop transcript and the panel (#1075). */
export const usageLimit = {
  page: "verification/desktop/fixtures/usage-limit/index.html",
  desktop: "#desktop",
  panel: "#panel",
  card: "[data-usage-limit]",
  detail: "[data-usage-limit-detail]",
  toggle: "Auto-continue this project's threads when limits reset",
}

/** Provider recovery fixture and accessible controls (#501). */
export const providerSignIn = {
  page: "verification/desktop/fixtures/provider-sign-in/index.html",
  panelPage: "verification/desktop/fixtures/provider-sign-in/panel.html",
  card: ".provider-sign-in",
  button: ".provider-sign-in [data-action=sign-in]",
  retry: ".provider-sign-in button.is-quiet",
  failure: ".provider-sign-in [role=status]",
}

/** Controlled gateway replies under the production desktop source/store (#532). */
export const messageSync = {
  page: "verification/desktop/fixtures/message-sync/index.html",
  title: "Nessa: message synchronization",
  session: "Message synchronization",
}

/** Real gateway mode publications consumed by the production panel and source (#712). */
export const modePublication = {
  more: ["button", { name: "More options", exact: true }],
  approval: ["button", { name: /Tool approval/ }],
  autoLabel: ["button", { name: /Tool approval.*Auto/ }],
  askLabel: ["button", { name: /Tool approval.*Ask/ }],
  page: "verification/desktop/fixtures/mode-publication/index.html",
  panel: "[data-mode-panel]",
  value: "[data-mode-value]",
  auto: "[data-tray-focus=mode-auto]",
  ask: "[data-tray-focus=mode-ask]",
}

/** Production panel Messages catalogue fixture (#722). */
export const panelListFollow = {
  page: "verification/desktop/fixtures/panel-list-follow/index.html",
  panel: "[data-panel-list-follow]",
  row: "[data-slot=conversation-history-item]",
}

/**
 * The published-files fixture (`fixtures/published-files/`, slice D2b): the
 * desktop window and two panel transcripts, each card a file an agent
 * published (`src/conversation/ui/published-files.tsx`).
 */
export const publishedFiles = {
  page: "verification/desktop/fixtures/published-files/index.html",
  title: "Nessa: published files",
  /** The desktop window's half of the page, and the panels'. */
  desktop: "#root",
  panel: "#panel",
  loosePanel: "#panel-loose",
  /** One file's card, by the name it was published under. */
  card: (name) => `[data-published-file="${name}"]`,
  /** Where a card's picture stands: shown, loading, failed or unread. */
  picture: "[data-held-file]",
  shownPicture: '[data-held-file="shown"] img',
  save: (name) => `button[aria-label="Save ${name}"]`,
  status: '[role="status"]',
  download: "a[download]",
  notKept: "No longer kept",
  notLoaded: "Couldn’t load",
  notSaved: "Couldn’t save",
  retry: "Retry",
  /** The empty welcome a conversation with nothing in it shows. */
  welcome: "Nothing here yet",
  /** Every picture the fixture publishes that is held and readable. */
  pictures: [
    "noise.png",
    ...Array.from({ length: 10 }, (_, index) => `tile-${index}.png`),
  ],
}

/**
 * The transcript-notes fixture (`fixtures/transcript-notes/`): the desktop
 * window and the panel's transcript of one conversation, each note a row of
 * its own (`src/conversation/ui/transcript-note.tsx`).
 */
/**
 * The turn-outcomes fixture (`fixtures/turn-outcomes/`): a failed, cancelled,
 * and unresolved turn, a question, and a withheld-review notice, on the
 * desktop window and the panel.
 */
export const turnOutcomes = {
  page: "verification/desktop/fixtures/turn-outcomes/index.html",
  title: "Nessa: turn outcomes",
  desktop: "#root",
  panel: "#panel",
  /** How the desktop says a turn ended. */
  terminal: "[data-turn-terminal]",
  /** The gateway's notice, in its own words. */
  notice: "[data-interaction-notice]",
  /** Act in the conversation pane; Needs you also renders these questions. */
  question: (id) => `${css.pane} [data-question="${id}"]`,
  choice: "[data-slot='questionnaire-choice']",
}

export const transcriptNotes = {
  page: "verification/desktop/fixtures/transcript-notes/index.html",
  title: "Nessa: transcript notes",
  /** The desktop window's half of the page, and the panel's. */
  desktop: "#root",
  panel: "#panel",
  /** Every note's row, and one by its id. */
  anyNote: "[data-note]",
  note: (id) => `[data-note="${id}"]`,
  /** Who left it, where it stands, and what it says, inside a row. */
  label: "[data-note-label]",
  status: "[data-note-status]",
  text: "[data-note-text]",
  /** What a turn says on each surface: the desktop's bubbles and replies, the panel's bubbles. */
  said: ".workspace-bubble, .workspace-message-body, [data-slot='chat-bubble']",
  /** A bounded-view history notice in the desktop transcript. */
  history: (kind) => `[data-history-extent="${kind}"]`,
}

/**
 * The transcript-unreadable fixture (`fixtures/transcript-unreadable/`): one
 * conversation whose saved record could not be read, as one line on the
 * desktop window and the panel (`src/conversation/ui/unreadable-part.tsx`).
 */
export const transcriptUnreadable = {
  page: "verification/desktop/fixtures/transcript-unreadable/index.html",
  title: "Nessa: unreadable record",
  desktop: "#root",
  panel: "#panel",
  anyLine: "[data-unreadable]",
  line: (id) => `[data-unreadable="${id}"]`,
  /** Where a future report action attaches. Present, and empty, on every line. */
  report: "[data-unreadable-report]",
  said: ".workspace-bubble, .workspace-message-body, [data-slot='chat-bubble']",
}

/** Retained user inputs through the desktop projection and message renderer. */
export const userAttachments = {
  page: "/verification/desktop/fixtures/user-attachments/index.html",
  ready: "[data-user-attachments]",
  case: (phase, kind) => `[data-input-case="${phase}-${kind}"]`,
  tiles: ".nessa-message-images li",
  lists: ".nessa-message-images",
  text: ".workspace-bubble p",
  pictures: "img",
  controls: "button",
}

/**
 * The composer's controls a person uses in one conversation: Send and the
 * Stop it turns into while a turn runs (one `button.desktop-send`, told apart
 * by its name), and the access shield with its menu. `conversation-stress.mjs`
 * drives them.
 */
export const composerControls = {
  attachFiles: ["button", { name: "Attach files", exact: true }],
  attachment: ".desktop-composer-image",
  send: ["button", { name: "Send", exact: true }],
  stop: ["button", { name: "Stop", exact: true }],
  access: '[data-slot="composer-access-mode"]', // data-access-mode is ask-approval | auto-approval | full-access
  accessMenu: '[data-slot="composer-access-mode-content"]',
  /** The menu item for each access mode, by the gateway's name for it. */
  accessItem: {
    ask: ["menuitemradio", { name: "Ask for approval", exact: true }],
    auto: ["menuitemradio", { name: "Auto approval", exact: true }],
    full: ["menuitemradio", { name: "Full access", exact: true }],
  },
  /** The shield's value for each access mode. */
  accessValue: { ask: "ask-approval", auto: "auto-approval", full: "full-access" },
  /**
   * Anything in the composer but the draft, its row of controls and the
   * circle a quiet pane folds it to. The composer says nothing of its own
   * (`ComposerNote` in `src/desktop/ui/composer.tsx`): this matches nothing.
   */
  said: ".desktop-composer > :not(.desktop-composer-body, .desktop-composer-row, .desktop-composer-wake), .desktop-composer [role=status], .desktop-composer [role=alert], .desktop-composer [aria-live]",
  /** The model picker's tooltip anchor, which says the picker's note (`modelPickerNote`). */
  pickerNote: '.desktop-tip-anchor:has(> [data-slot="model-level-picker-trigger"])',
  /** Words of the picker's note for a switch to an agent not signed in where the chat runs (`composer-model.ts`). */
  signInRequired: "isn’t signed in where this chat runs",
}

export function sessionRowById(id) {
  return `[data-session-row="${id}"]`
}

/** Deterministic production-hook/component ordering fixture for #1087. */
export const userFlowOrdering = {
  page: "/verification/conversation/user-flow-ordering.html",
  ready: "[data-user-flow-ordering]",
  download: 'button[aria-label^="Download Claude"]',
  permissionSection: 'section[aria-label="Permission revoke ordering fixture"]',
  revokeRequests: 'output[aria-label="Revoke requests"]',
  installRequests: 'output[aria-label="Installation requests"]',
  expanded: 'output[aria-label="Expanded editor"]',
}

/** Controlled native-hook/notification permission owners, #1087 follow-up. */
export const settingsActionOwners = {
  page: "/verification/desktop/fixtures/settings-action-owners/index.html",
  ready: "[data-settings-action-owners]",
  native: 'section[aria-label="Native hook ownership"]',
  notices: 'section[aria-label="Notification permission ownership"]',
  claude: '[data-setting="claude-native-hooks"] [role="switch"]',
  codex: '[data-setting="codex-native-hooks"] [role="switch"]',
  nativeCounts: 'output[aria-label="Native request counts"]',
  noticeCounts: 'output[aria-label="Notice request counts"]',
  allow: 'button:has-text("Allow")',
  acknowledgeA: "A acknowledges save",
  rereadA: "A finishes reread",
  replaceNative: "Replace native source",
  refuseB: "B refuses save",
  grantA: "A grants notification access",
  grantB: "B grants notification access",
  replaceNotice: "Replace notification source",
}

/** The dev-only teams preview (src/desktop/teams/preview.tsx), #1688. */
export const teamsPreview = {
  page: "/teams-preview.html",
  ready: ".teams-list, .teams-page, .teams-access, .teams-choices",
  row: ".teams-card[role=list] > [role=listitem]",
  rowMain: ".teams-row-main",
  find: 'input[aria-label="Find a team"]',
  actions: 'button[aria-label="Team actions"]',
  rename: 'input[aria-label="Team name"]',
  personName: 'input[aria-label="Person\'s name"]',
  title: ".teams-title",
  dialog: "[role=dialog]",
  radio: "[role=radio]",
  refusal: ".teams-refusal",
}

export const costLimits = {
  page: "verification/desktop/fixtures/cost-limits/index.html",
  usage: "[data-usage]",
  row: "[data-usage-row]",
  cell: "[data-cost-limit]",
  cap: "[data-usage-cap]",
  editor: "[data-usage-editor]",
  tab: "Usage & limits",
  allTeams: "All teams",
  section: "[data-usage-cost-limit]",
  stop: "[data-usage-stop]",
}

/** The dev-only shares preview (src/desktop/shares/fixture/preview.tsx): Shared with you and a shared project. */
export const sharesPreview = {
  page: "/shares-preview.html",
  scenario: "/shares-preview.html?scenario=shared-work",
  activeScenario: "[data-shared-work-scenario]",
  otherGateway: '[data-shared-work-scenario][data-other-gateway="true"]',
  taskSubscriptions: "[data-task-subscriptions]",
  ready: "[data-shared-with-you] .shared-row, [data-shared-project] .project-chats-row",
  tasks: '[data-shared-project] [data-tab="tasks"]',
  taskRow: '[data-shared-project] [id^="issue-row-"]',
}

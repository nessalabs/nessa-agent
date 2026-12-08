import { names } from "../selectors.mjs"

export const localLifetimeRoles = {
  start: ["button", { name: "Start original close", exact: true }],
  restore: ["button", { name: "Restore replacement", exact: true }],
  finish: ["button", { name: "Finish original close", exact: true }],
}

export const owningTranscriptMessage =
  "xpath=ancestor::*[@data-role and contains(concat(' ', normalize-space(@class), ' '), ' workspace-message ')][1]"

export const modules = {
  drop: "/src/desktop/split-panes/model/drop.ts",

  gatewaySource: "/src/desktop/workspace/adapters/gateway/gateway-source.ts",

  hostTable: "/src/desktop/widgets/model/host-table.ts",
}

export const catalogueFile = new URL(
  "../../../../../crates/nessa-sdk/data/models.json",
  import.meta.url,
)

export const overviewFilterKeys = {
  ongoing: "1",
  all: "2",
  any: "3",
  today: "4",
  week: "5",
  month: "6",
}

export const layouts = ["columns", "sidebar"]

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

export const leaseRoles = {
  whereItRuns: ["region", { name: "Where it runs", exact: true }],
}

export const readinessVerification = {
  checkingButton: "Checking…",
  retryButton: "Check again",
  readyObservation: "false:ready",
  buttons: "button",
}

export const appReview = {
  page: "verification/desktop/fixtures/app-review/index.html",
  session: "Clean up the stale rows",
  sessionId: "0b9a3c1e-5d2f-4a7b-8c6d-1e2f3a4b5c6d",

  head: (tool) => names.appAsks("mcptest", tool),

  row: (tool) =>
    `Clean up the stale rows. ${names.appAsks("\u2068mcptest\u2069", `\u2068${tool} {}\u2069`)}.`,
  tool: "app_delete_row",

  appTool: "show_rows",
  server: "mcptest",

  message: "Plot May next to April",

  messageHead: names.appAsksToMessage("mcptest"),

  messageRow: `Clean up the stale rows. ${names.appAsksToMessage("\u2068mcptest\u2069")}.`,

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

  title: "Nessa: an app's review",
}

export const messageSync = {
  page: "verification/desktop/fixtures/message-sync/index.html",
  title: "Nessa: message synchronization",
  session: "Message synchronization",
}

export const panelListFollow = {
  page: "verification/desktop/fixtures/panel-list-follow/index.html",
  panel: "[data-panel-list-follow]",
  row: "[data-slot=conversation-history-item]",
}

export const publishedFiles = {
  page: "verification/desktop/fixtures/published-files/index.html",
  title: "Nessa: published files",

  desktop: "#root",
  panel: "#panel",
  loosePanel: "#panel-loose",

  card: (name) => `[data-published-file="${name}"]`,

  picture: "[data-held-file]",
  shownPicture: '[data-held-file="shown"] img',
  save: (name) => `button[aria-label="Save ${name}"]`,
  status: '[role="status"]',
  download: "a[download]",
  notKept: "No longer kept",
  notLoaded: "Couldn’t load",
  notSaved: "Couldn’t save",
  retry: "Retry",

  welcome: "Nothing here yet",

  pictures: [
    "noise.png",
    ...Array.from({ length: 10 }, (_, index) => `tile-${index}.png`),
  ],
}

export const transcriptNotes = {
  page: "verification/desktop/fixtures/transcript-notes/index.html",
  title: "Nessa: transcript notes",

  desktop: "#root",
  panel: "#panel",

  anyNote: "[data-note]",
  note: (id) => `[data-note="${id}"]`,

  label: "[data-note-label]",
  status: "[data-note-status]",
  text: "[data-note-text]",

  said: ".workspace-bubble, .workspace-message-body, [data-slot='chat-bubble']",

  history: (kind) => `[data-history-extent="${kind}"]`,
}

export const transcriptUnreadable = {
  page: "verification/desktop/fixtures/transcript-unreadable/index.html",
  title: "Nessa: unreadable record",
  desktop: "#root",
  panel: "#panel",
  anyLine: "[data-unreadable]",
  line: (id) => `[data-unreadable="${id}"]`,

  report: "[data-unreadable-report]",
  said: ".workspace-bubble, .workspace-message-body, [data-slot='chat-bubble']",
}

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

export function sessionRowById(id) {
  return `[data-session-row="${id}"]`
}

export const userFlowOrdering = {
  page: "/verification/conversation/user-flow-ordering.html",
  ready: "[data-user-flow-ordering]",
  download: 'button[aria-label^="Download Claude"]',
  permissionSection: 'section[aria-label="Permission revoke ordering fixture"]',
  revokeRequests: 'output[aria-label="Revoke requests"]',
  installRequests: 'output[aria-label="Installation requests"]',
  expanded: 'output[aria-label="Expanded editor"]',
}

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

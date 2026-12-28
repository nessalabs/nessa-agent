export const css = {
  devicesAddAction: '[data-devices-action="add"]',
  workspace: "[data-workspace]",
  sendFailure: "[data-send-failure]",
  transcript: ".workspace-transcript",
  message: ".workspace-message[data-role]",
  newProject: ".new-project",

  sidebar: ".workspace-sidebar",
  sidebarViewToggle: ".sidebar-view-toggle",
  sidebarPlace: ".sidebar-place",
  placeView: '[data-cover="place-view"]',
  issuesProjectRow:
    ".issues-side :is([aria-labelledby^='issues-side-projects'], [aria-label='Projects']) [data-row]:not([aria-label='Projects'])",
  projectPage: ".project-page",
  peekConversation: ".agents-peek",
  homeCustomize: ".workspace-pane-home .desktop-header-customize",

  settings: ".settings",
  settingsCategory: ".settings-nav-item",
  tunnel: "[data-tunnel]",
  tunnelMore: "[data-tunnel-more]",
  tooltip: ".desktop-tooltip",
}

export const selectorFor = {
  sessionListRowFor: (id) => `.workspace-list [data-session-row="${id}"]`,
}

export const keys = {
  toggleSidebar: "Meta+KeyB",
  newSession: "Meta+KeyN",
  settings: "ControlOrMeta+Comma",
}

export const names = {
  devicesPlace: "Devices",
  teams: "Teams",
  modelWithLeastLevel: "GPT-5.6 Sol",
}

export const composerControls = {
  accessValue: { ask: "ask-approval", full: "full-access" },
}

export const teamsPreview = {
  page: "/teams-preview.html",
  ready: ".teams-list, .teams-page, .teams-access, .teams-choices",
}

export const costLimits = {
  page: "verification/desktop/fixtures/cost-limits/index.html",
  usage: "[data-usage]",
  row: "[data-usage-row]",
  cell: "[data-cost-limit]",
  cap: "[data-usage-cap]",
  editor: "[data-usage-editor]",
  tab: "Usage and limits",
  allTeams: "All teams",
  section: "[data-usage-cost-limit]",
  stop: "[data-usage-stop]",
}

export const githubIssuesPreview = {
  page: "/github-issues-preview.html",
  ready: ".gh-row",
  diagram: ".gh-md svg[aria-roledescription]",
}

export const sharesPreview = {
  page: "/shares-preview.html",
  ready: "[data-shared-with-you] .shared-row, [data-shared-project] .project-chats-row",
  tasks: '[data-shared-project] [data-tab="tasks"]',
  taskRow: '[data-shared-project] [id^="issue-row-"]',
}

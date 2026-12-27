import { narrowCardFindings, readCardParts } from "../pages/agent-card-geometry.ts"
import { selectionScreens, settleChat, turnOutcomesPage } from "./model-selection.mjs"
import { awsSetupPage, openAwsSetup } from "./aws-setup-fixture.mjs"
import { seededSearch } from "./seeded-load.mjs"
import {
  costLimits,
  css,
  githubIssuesPreview,
  keys,
  names,
  selectorFor,
  sharesPreview,
  teamsPreview,
} from "./selectors.mjs"

async function openProviderReview(page) {
  const dark = await page.evaluate(() =>
    document.documentElement.classList.contains("dark"),
  )
  await page.emulateMedia({ colorScheme: dark ? "dark" : "light" })
  await page.locator(".issue-provider-row").first().click()
  await page.getByText("View reviews", { exact: true }).click()
}

const longChatSpec = {
  seed: 1795,
  now: 1_700_000_000_000,
  sessions: 3,
  longTranscripts: 1,
  messages: 12,
  messageCharacters: 600,
  unreadTurns: 60,
}

const TEAMS = "src/desktop/teams/ui/"

const teams = (view, files, query = "") => ({
  name: `teams-${view}`,
  page: `${teamsPreview.page}?view=${view}${query}`,
  ready: teamsPreview.ready,
  size: { width: 760, height: 900 },
  sources: [
    "teams-preview.html",
    "src/desktop/teams/preview.tsx",
    `${TEAMS}teams.css`,
    `${TEAMS}team-marks.tsx`,
    ...files.map((file) => (file.startsWith("src/") ? file : `${TEAMS}${file}`)),
  ],
})

const awsSetup = (state) => ({
  name: `devices-aws-${state}`,
  page: `/${awsSetupPage(state)}`,
  ready: css.workspace,
  size: { width: 1280, height: 860 },
  sources: [
    "verification/eval/desktop/fixtures/aws-setup/",
    "src/desktop/devices/ui/",
    "src/desktop/devices/model/aws-",
    `${TEAMS}radio-list.tsx`,
  ],
  open: (page) => openAwsSetup(page, state),
})

const joinCardSources = [
  "src/desktop/devices/ui/add-organization.tsx",
  "src/desktop/devices/ui/join-art.tsx",
  "src/desktop/devices/ui/join-organization.css",
  "src/desktop/devices/model/join-organization.ts",
  "src/desktop/workspace/ui/workspace-switcher.",
  "nessa-ui-revision",
]

const SHARES = "src/desktop/shares/"

const librarySources = [
  "src/desktop/library/",
  "src/desktop/ui/file-glyph/",
  "src/desktop/ui/folder/",
]
const FOLDER = "[data-library-own-folder]"

const libraryActions = (name, act) => ({
  name: `library-actions-${name}`,
  page: "/desktop.html?cloud=library-all",
  ready: css.workspace,
  size: { width: 1440, height: 900 },
  open: async (page) => {
    await openLibrary(page)
    await page.getByRole("tab", { name: "Artifacts" }).click()
    await page.locator(FOLDER).first().waitFor()
    await act(page)
  },
  sources: librarySources,
})

const MADE_UP_KEY = `sk-proj-${"M4deUp0nly7Key".repeat(3)}`
const secretScreens = [
  {
    name: "found",
    text: `Check ${MADE_UP_KEY}`,
    then: async (page) => page.keyboard.press("Enter"),
  },
  {
    name: "found-narrow",
    width: 640,
    text: `Check ${MADE_UP_KEY} and gsk_${"M4deUp0nly7KeyTw0".repeat(3)}x`,
    then: async (page) => page.keyboard.press("Enter"),
  },
  { name: "vault", text: "Use @vault", then: async () => {} },
  {
    name: "new",
    text: "Use @vault",
    then: async (page) => page.locator('[data-secret-pick="new"]').click(),
  },
  {
    name: "bad-name",
    text: `Check ${MADE_UP_KEY}`,
    then: async (page) => {
      await page.keyboard.press("Enter")
      await page.locator(".secret-step-name").first().fill("2_KEY")
      await page.keyboard.press("Enter")
      await page.locator(".secret-step-problem").waitFor()
    },
  },
  {
    name: "kept",
    text: `Check ${MADE_UP_KEY}`,
    then: async (page) => {
      await page.keyboard.press("Enter")
      await page.getByRole("button", { name: "Use in this chat" }).click()
      await page.locator("[data-key-pill]").first().waitFor()
      await page.keyboard.type("Again with @vault")
    },
  },
].map(({ name, text, then, width = 1280 }) => ({
  name: `secret-step-${name}`,
  page: "/desktop.html",
  ready: ".desktop-composer [data-composer-field][contenteditable=true]",
  size: { width, height: 800 },
  open: async (page) => {
    await page
      .locator(".desktop-composer [data-composer-field][contenteditable=true]")
      .first()
      .click()
    await page.keyboard.type("Hello ")
    await page.keyboard.insertText(text)
    await then(page)
    await page.locator("[data-secret-step]").waitFor()
    await page.waitForTimeout(300)
  },
  scope: ".workspace-dock",
  sources: ["src/desktop/secrets/ui/"],
}))

const githubIssues = (name, open) => ({
  name: `github-issues-${name}`,
  page: githubIssuesPreview.page,
  ready: githubIssuesPreview.ready,
  size: { width: 1200, height: 900 },
  sources: [
    "github-issues-preview.html",
    "src/desktop/github-issues/fixture/",
    "src/desktop/github-issues/ui/",
    "nessa-ui-revision",
  ],
  open,
})

async function openGithubIssue(page) {
  await page.locator(githubIssuesPreview.ready).first().click()
  await page.locator(githubIssuesPreview.diagram).waitFor()
  await page
    .getByRole("button", { name: /expand/i })
    .first()
    .waitFor()
}

const chatPlaceSources = [
  "src/desktop/workspace/ui/chrome/chat-place.",
  "src/desktop/workspace/ui/chrome/cloud-sign.",
  "src/desktop/workspace/ui/chrome/chat-context.",
  "src/desktop/workspace/adapters/in-memory/sample-chat-places.",
]

const linkedFolderSources = [
  "src/desktop/workspace/ui/transcript/folder-ask-card.",
  "src/desktop/workspace/ui/transcript/folder-question.",
  "src/desktop/workspace/ui/transcript/publish-ask-card.",
  "src/desktop/workspace/ui/channel-settings/linked-folders.",
  "src/desktop/workspace/ui/linked-folder-failure.",
  "src/desktop/workspace/adapters/in-memory/sample-chat-places.",
]

const linkedFolder = (name, open) => ({
  name: `linked-folder-${name}`,
  page: "/desktop.html?chat-place=asks",
  ready: css.workspace,
  size: { width: 1280, height: 860 },
  open: async (page) => {
    await page
      .locator(".workspace-session", { hasText: "Split panes for the chat" })
      .first()
      .click()
    await page.mouse.move(0, 0)
    await open(page)
    await page.waitForTimeout(300)
  },
  sources: linkedFolderSources,
})

const linkedFolderScreens = [
  linkedFolder("asked", (page) =>
    page.locator("[data-folder-ask]").scrollIntoViewIfNeeded(),
  ),
  linkedFolder("settings", async (page) => {
    await page.locator("[data-channel-settings-open]").first().press("Enter")
    await page.locator("[data-linked-folder]").first().scrollIntoViewIfNeeded()
  }),
]

const chatPlace = (name, scene, then = async () => {}) => ({
  name: `chat-place-${name}`,
  page: `/desktop.html?chat-place=${scene}`,
  ready: css.workspace,
  size: { width: 1280, height: 860 },
  open: async (page) => {
    await page
      .locator(".workspace-session", { hasText: "Split panes for the chat" })
      .first()
      .click()
    await page.locator("[data-chat-context-button]").first().click()
    await page.locator("[data-chat-place]").waitFor()
    await then(page)
    await page.waitForTimeout(300)
  },
  sources: chatPlaceSources,
})

const handover = (name, scene, open) => ({
  name: `handover-${name}`,
  page: `/desktop.html?handover=${scene}`,
  ready: css.workspace,
  size: { width: 1280, height: 860 },
  open: async (page) => {
    await open(page)
    await page.mouse.move(0, 0)
    await page.waitForTimeout(300)
  },
  sources: [
    "src/desktop/handovers/ui/",
    "src/desktop/workspace/ui/handover/",
    "src/desktop/workspace/adapters/in-memory/sample-handovers.ts",
    "src/desktop/workspace/model/handover.ts",
  ],
})

const handedChat = (page) =>
  page.locator(".workspace-session", { hasText: "Frost" }).first().click()

const handedInTheMenu = async (page) => {
  await handedChat(page)
  await page.getByRole("button", { name: "Pane Actions" }).first().click()
}

const inTheProject = async (page) => {
  await issuesLayout(page)
  await page.locator(".issues-side").getByText("desktop-app", { exact: true }).click()
  await page.locator(".issues-add").first().click()
}

const handoffsTab = async (page) => {
  await inTheProject(page)
  await page.locator(".project-new-tab-tiles button", { hasText: "Handoffs" }).click()
  await page.locator("[data-handoffs]").waitFor()
}

const handoverScreens = [
  handover("asked", "asked", handedChat),
  handover("theirs", "theirs", handedChat),
  handover("stuck", "stuck", handedChat),
  handover("menu", "ready", handedInTheMenu),
  handover("dialog", "ready", async (page) => {
    await handedInTheMenu(page)
    await page.getByRole("menuitem", { name: "Hand Off…" }).click()
    await page.locator("[data-handover-dialog]").waitFor()
  }),
  handover("take-back", "theirs", async (page) => {
    await handedChat(page)
    await page.locator("[data-handover-bar] button").click()
    await page.locator("[data-take-back]").waitFor()
  }),
  handover("new-tab", "invitations", inTheProject),
  { ...handover("tab", "invitations", handoffsTab), scope: "[data-handoffs]" },
  handover("place", "invitations", async (page) => {
    await page.getByRole("button", { name: /^Handoffs/ }).click()
    await page.locator("[data-handoffs]").waitFor()
  }),
]

const openPlaces = (page) => page.locator("[data-chat-place-open]").click()

const chatPlaceScreens = [
  chatPlace("home-open", "home", openPlaces),
  chatPlace("going", "going"),
  chatPlace("there-open", "there", openPlaces),
  chatPlace("returning-open", "returning", openPlaces),
  chatPlace("failed", "home", async (page) => {
    await openPlaces(page)
    await page.locator('[data-chat-place-choice="cloud"]').click()
    await page.getByRole("button", { name: "Try again" }).waitFor()
  }),
  {
    name: "chat-place-recents",
    page: "/desktop.html?chat-place=loose",
    ready: css.workspace,
    size: { width: 1280, height: 860 },
    open: async (page) => {
      await issuesLayout(page)
      await page.locator(".issues-side-new").first().click()
      await page.getByRole("button", { name: "Chats", exact: true }).click()
      await page.getByText("Split panes for the chat workspace").first().click()
      await page.getByRole("button", { name: "Open as a tab" }).first().click()
      await page.locator(".issues-side [data-cloud-sign]").first().waitFor()
    },
    sources: [
      "src/desktop/issues/ui/general-tabs.tsx",
      "src/desktop/issues/ui/issues-sidebar.",
      "src/desktop/workspace/ui/chrome/cloud-sign.",
    ],
  },
]

const sharedProjectSources = [
  "shares-preview.html",
  `${SHARES}fixture/preview.tsx`,
  `${SHARES}ui/shared-project.tsx`,
  `${SHARES}ui/shares-context.tsx`,
  `${SHARES}ui/shares.css`,
  "src/desktop/issues/ui/project-page.",
  "src/desktop/issues/ui/project-chats.",
]

const ARTIFACTS = "src/desktop/workspace/ui/artifacts/"

const libraryTabSources = [
  "src/desktop/issues/ui/artifact-tab.",
  "src/desktop/issues/ui/chat-bubble.",
  "src/desktop/issues/ui/home-tab.",
  "src/desktop/issues/ui/library-new-tab.",
  "src/desktop/issues/ui/new-tab.",
  "src/desktop/issues/ui/tab-strip.",
  "src/desktop/issues/ui/tab-label.",
  "src/desktop/issues/ui/project-page.",
  "src/desktop/issues/ui/issues-sidebar.",
]

async function openIssuesLibrary(page) {
  await chooseIssuesLayout(page)
  await page.locator(".issues-side").getByText("Library", { exact: true }).click()
  await page.locator("[data-library-page] [data-library-card]").first().waitFor()
}

async function openLibraryTab(page) {
  await openIssuesLibrary(page)
  await page.getByRole("button", { name: "Open Cells study sheet" }).click()
  await page.locator(".artifact-tab-body h1").first().waitFor()
}

const openArtifactChat = async (page) => {
  await page.keyboard.press("ControlOrMeta+k")
  await page.keyboard.type("Remove the vault passphrase")
  await page.keyboard.press("Enter")
  await page.locator("[data-artifact-chip]").first().waitFor()
}

const openDashboardChat = async (page) => {
  await page.keyboard.press("ControlOrMeta+k")
  await page.keyboard.type("Dashboard of open and closed issues")
  await page.keyboard.press("Enter")
  await page.locator('[data-artifact-chip$=".dashboard.json"]').first().click()
  await page.locator("[data-dashboard]").waitFor()
}

const artifactSources = [
  ARTIFACTS,
  "src/desktop/workspace/ui/chat-views/",
  "src/desktop/workspace/adapters/in-memory/sample-artifacts.ts",
]

const liveDocumentSources = [
  "src/desktop/live-docs/",
  `${ARTIFACTS}artifact-document.tsx`,
  `${ARTIFACTS}artifacts.css`,
]

const TOASTS = [
  "src/desktop/toasts/ui/toast-stack.tsx",
  "src/desktop/toasts/ui/toast-stack.css",
  "src/desktop/toasts/ui/toaster.tsx",
  "src/desktop/ui/notice-card.css",
  "src/desktop/ui/icon-button.",
]

const SSH_HOSTS = [
  "src/desktop/devices/ui/ssh-hosts.tsx",
  "src/desktop/devices/ui/devices-view.tsx",
  "src/desktop/settings/ui/ssh-hosts-group.tsx",
  "src/desktop/settings/ui/item-row.css",
  "src/desktop/settings/ui/settings-controls.tsx",
  "src/desktop/workspace/ui/terminals/command-terminal.tsx",
]

async function advancedDevices(page) {
  const dark = await page.evaluate(() =>
    document.documentElement.classList.contains("dark"),
  )
  await page.evaluate(() =>
    localStorage.setItem(
      "nessa.desktop.app-mode",
      JSON.stringify({ mode: "advanced", picks: {} }),
    ),
  )
  await page.reload({ waitUntil: "domcontentloaded" })
  await page.locator('[data-devices-action="add"]').first().waitFor()
  await page.evaluate((on) => document.documentElement.classList.toggle("dark", on), dark)
}

const chatImageSources = [
  "src/desktop/workspace/ui/chat-views/chat-image.tsx",
  "src/desktop/workspace/ui/chat-views/save-held-file.tsx",
  "src/desktop/workspace/ui/transcript/transcript.css",
  "src/conversation/ui/published-files.tsx",
  "src/conversation/ui/message-images.tsx",
]

const sketchPicture = (page) =>
  page
    .locator('[data-published-file="unlock-sketch.svg"]')
    .getByRole("button", { name: "Open unlock-sketch.svg" })

const terminalSources = [
  "src/desktop/workspace/ui/panes/terminal-pane.",
  "src/desktop/workspace/adapters/in-memory/in-memory-terminals.ts",
  "src/desktop/workspace/ui/terminals/terminal-rows.tsx",
  "src/desktop/workspace/ui/terminals/terminal-source.tsx",
]

async function openTerminal(page, within) {
  await page.evaluate(() => document.activeElement?.blur())
  await page.keyboard.press("ControlOrMeta+j")
  await page
    .locator(`${within} .workspace-terminal-pane [data-slot="terminal-row"]`)
    .first()
    .waitFor()
  await page.locator(`${within} .workspace-terminal-pane`).hover()
  await page.waitForTimeout(400)
}

const appPaneSources = [
  "src/desktop/workspace/ui/panes/app-pane.",
  "src/desktop/installed-apps/ui/mounted-app-page.",
  "src/desktop/installed-apps/ui/keeps-picks.tsx",
  "src/desktop/widgets/app/ui/sandboxed-document-frame.tsx",
]

async function openStudentApp(page) {
  await page
    .locator('[data-plugin="app:student-workspace"] [data-slot="plugin-tile"]')
    .click()
  await page.locator('[data-installed-app="student-workspace"]').waitFor()
}

async function openAppPane(page, query) {
  await page.evaluate(() => document.activeElement?.blur())
  await page.keyboard.press("ControlOrMeta+k")
  await page.locator(".workspace-switcher input").fill(query)
  await page.locator('.workspace-switcher [role="group"][aria-label="Apps"]').waitFor()
  await page.keyboard.press("Enter")
  await page.locator(".workspace-app-pane [data-mounted-app-frame]").waitFor()
  await page.waitForTimeout(400)
}

const appPickSources = [
  "src/desktop/installed-apps/ui/app-pick.tsx",
  "src/desktop/installed-apps/ui/use-frame-bridge.ts",
]

async function openAppPick(page, asks, picker) {
  await openAppPane(page, "Results of the spring")
  await page
    .locator(".workspace-app-pane")
    .frameLocator("iframe[data-mounted-app-frame]")
    .frameLocator("iframe")
    .getByRole("button", { name: asks })
    .click()
  await page.locator(picker).first().waitFor()
  await page.waitForTimeout(400)
}

const appHomeSources = [
  "src/desktop/issues/ui/app-homes.",
  "src/desktop/issues/ui/project-page.",
  "src/desktop/issues/ui/issues-sidebar.tsx",
]

async function appHome(page) {
  await issuesLayout(page)
  await page
    .locator(".issues-side")
    .getByText("Student workspace", { exact: true })
    .first()
    .click()
  await page.locator(".app-home:not([hidden]) [data-mounted-app-frame]").waitFor()
  await page.waitForTimeout(400)
}

const appChatsSources = [
  ...appHomeSources,
  "src/desktop/issues/ui/new-tab.",
  "src/desktop/issues/ui/own-chats.",
  "src/desktop/issues/ui/project-chats.",
  "src/desktop/issues/ui/projects-page.",
  "src/desktop/issues/ui/tab-strip.",
  "src/desktop/issues/ui/tab-faces.",
  "src/desktop/workspace/adapters/in-memory/sample-app-project.ts",
]

const appChats = (name, chats, open) => ({
  name: `app-with-chats-${name}`,
  page: `/desktop.html?appChats=${chats}`,
  ready: css.workspace,
  size: { width: 1280, height: 860 },
  open,
  sources: appChatsSources,
})

async function appNewTab(page) {
  await appHome(page)
  await page.getByRole("button", { name: "Add", exact: true }).click()
  await page.locator(".project-new-tab-tile").first().waitFor()
}

async function appOwnNewTab(page) {
  await appHome(page)
  await page.getByRole("button", { name: "Add", exact: true }).click()
  await page.locator("[data-app-view]:not([hidden]) [data-mounted-app-frame]").waitFor()
  await page.waitForTimeout(400)
}

async function appChatsTab(page) {
  await appNewTab(page)
  await page.locator(".project-new-tab-tile", { hasText: "Chats" }).click()
  await page.getByRole("heading", { name: "Chats", exact: true }).waitFor()
}

async function chatWithCompanions(page) {
  await appChatsTab(page)
  await page
    .getByText("Plan the week before the biology exam", { exact: true })
    .first()
    .click()
  await page.locator("[data-companion], [data-companions]").first().waitFor()
}

async function companionBig(page) {
  await chatWithCompanions(page)
  await page.locator('[data-companion="lab-notes/bench"]').click()
  await page.locator("[data-companion-view] [data-mounted-app-frame]").waitFor()
  await page.waitForTimeout(400)
}

async function companionList(page) {
  await page.locator("[data-companions]").last().click()
  await page.locator('[role="menuitem"][data-companion]').first().waitFor()
}

async function companionsListed(page) {
  await chatWithCompanions(page)
  await companionList(page)
  await page.waitForTimeout(400)
}

async function companionInAdvanced(page) {
  await advancedMode(page)
  await chatWithCompanions(page)
  await companionList(page)
  await page.locator('[role="menuitem"][data-companion="lab-notes/bench"]').click()
  await page.locator("[data-companion-view] [data-companions]").waitFor()
  await page.waitForTimeout(400)
}

const companionSources = [
  "src/desktop/workspace/ui/chat-views/chat-companion.",
  "src/desktop/workspace/ui/panes/composer-companions.tsx",
  "src/desktop/ui/composer.",
  "src/desktop/workspace/adapters/in-memory/sample-app-project.ts",
]

const companionScreens = [
  appChats("companion-button", "few&beside=one", chatWithCompanions),
  appChats("companions-several", "few&beside=several", companionsListed),
  appChats("companion-big", "few&beside=one", companionBig),
  {
    ...appChats("companion-narrow", "few&beside=several", companionInAdvanced),
    size: { width: 800, height: 760 },
  },
].map((screen) => ({ ...screen, sources: companionSources }))

const appChatsScreens = [
  appChats("page", "few", appHome),
  appChats("new-tab", "few", appNewTab),
  appChats("new-tab-own", "few&appNewTab=own", appOwnNewTab),
  appChats("new-tab-many", "many", appNewTab),
  appChats("list", "few", appChatsTab),
  appChats("list-empty", "none", appChatsTab),
  appChats("projects", "few", async (page) => {
    await appHome(page)
    await page
      .locator(".issues-side")
      .getByText("Projects", { exact: true })
      .first()
      .click()
    await page.locator(".projects-page").waitFor()
  }),
  appChats("unpinned", "few&appPinned=no", async (page) => {
    await issuesLayout(page)
    await page
      .locator(".issues-side")
      .getByText("Projects", { exact: true })
      .first()
      .click()
    await page.locator(".projects-page").getByText("Student workspace").waitFor()
  }),
]

async function reloadedInTheme(page, ready = css.workspace) {
  const dark = await page.evaluate(() =>
    document.documentElement.classList.contains("dark"),
  )
  await page.reload({ waitUntil: "domcontentloaded" })
  await page.locator(ready).waitFor()
  await page.evaluate((on) => document.documentElement.classList.toggle("dark", on), dark)
}

async function advancedMode(page) {
  await page.evaluate(() =>
    localStorage.setItem(
      "nessa.desktop.app-mode",
      JSON.stringify({ mode: "advanced", picks: {} }),
    ),
  )
  await reloadedInTheme(page)
}

async function projectSettings(page, project) {
  await page
    .locator(".workspace-sidebar nav")
    .getByText(project, { exact: true })
    .first()
    .hover()
  await page.locator(`[data-channel-settings-open="${project}"]`).click()
}

async function issuesLayout(page) {
  await page.evaluate(() =>
    localStorage.setItem("nessa.desktop.workspace-layout", "issues"),
  )
  await reloadedInTheme(page, ".issues-side")
}

const sharingSources = [
  "src/desktop/publish/",
  "src/desktop/ui/choice-menu.",
  "src/desktop/workspace/model/publish-ask.ts",
  "src/desktop/workspace/ui/transcript/publish-ask-card.",
]
const openTrip = '[data-artifact-chip]:has-text("Trip planner")'
const openNotes = '[data-artifact-chip]:has-text("Lisbon notes")'
const pressShare = '[data-artifact-action="publish"]'
const allSettings = 'button:has-text("All settings")'
const shareBox = ".publish-dialog"
const sharingScreens = [
  ["first", "publish-new", shareBox, openTrip, pressShare],
  ["live", "publish-live", shareBox, openTrip, pressShare],
  [
    "people",
    "people-list",
    shareBox,
    openTrip,
    pressShare,
    '[role="tab"]:has-text("People")',
  ],
  ["by-link", "page-by-link", shareBox, openTrip, pressShare],
  [
    "new-link",
    "page-by-link",
    'button:has-text("Make new link")',
    openTrip,
    pressShare,
    'button:has-text("New link…")',
  ],
  ["update", "publish-update", shareBox, openTrip, pressShare],
  ["down", "publish-down", shareBox, openTrip, pressShare],
  ["sign-in", "publish-sign-in", shareBox, openTrip, pressShare],
  ["limit", "limits-reached", shareBox, openTrip, pressShare],
  ["paused", "limits-paused", shareBox, openTrip, pressShare],
  ["paused-everyone", "limits-paused-everyone", shareBox, openTrip, pressShare],
  [
    "outage",
    "publish-live&cloudWeather=outage",
    ".cloud-error-code",
    openTrip,
    pressShare,
  ],
  ["doc", "doc-share", shareBox, openNotes, pressShare],
  ["draft", "build-draft", ".building-strip", openTrip],
  ["settings", "page-general", ".publish-page", openTrip, pressShare, allSettings],
  [
    "visits",
    "page-visits",
    ".publish-stats",
    openTrip,
    pressShare,
    allSettings,
    '[role="tab"]:has-text("Visits")',
  ],
  [
    "versions",
    "publish-versions",
    ".publish-page",
    openTrip,
    pressShare,
    allSettings,
    '[role="tab"]:has-text("Versions")',
  ],
  [
    "builders",
    "build-builders",
    ".publish-row",
    openTrip,
    pressShare,
    allSettings,
    '[role="tab"]:has-text("Builders")',
  ],
  [
    "merge",
    "build-merge",
    ".publish-row",
    openTrip,
    pressShare,
    'button:has-text("Merge…")',
  ],
  ["agents", "publish-agent", ".publish-ask-facts", 'button:has-text("Agents")'],
  ["question", "publish-agent", ".publish-ask", 'text="Publish the trip planner"'],
]

export const screens = [
  {
    name: "app-pane",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await openAppPane(page, "Results of the spring")
      await page.locator(".sidebar-mounted-app").hover()
    },
    sources: [
      ...appPaneSources,
      "src/desktop/installed-apps/ui/mounted-app-rows.tsx",
      "src/desktop/installed-apps/ui/mounted-app-menu.tsx",
    ],
  },
  {
    name: "app-folder-pick",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: (page) =>
      openAppPick(page, "Choose a folder", '[data-folder-window] [role="option"]'),
    sources: [...appPickSources, "src/desktop/folder-picker/"],
  },
  {
    name: "app-model-pick",
    page: "/desktop.html",
    ready: css.workspace,
    scope: '[data-slot="model-level-picker-list"]',
    size: { width: 1280, height: 800 },
    open: (page) =>
      openAppPick(page, "Choose a model", '[data-slot="model-level-picker-row"]'),
    sources: [
      ...appPickSources,
      "src/desktop/installed-apps/ui/choose-model.tsx",
      "src/desktop/ui/catalogue-model-picker.tsx",
    ],
  },
  {
    name: "side-chat-page",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: (page) => openAppPane(page, "Side chat"),
    sources: [...appPaneSources, "packages/nessa-client/examples/side-chat/index.html"],
  },
  {
    name: "side-chat-refused",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await page.locator("[data-session-row]").first().click({ button: "right" })
      await page.getByRole("menuitem", { name: "Start side chat" }).click()
      await page
        .locator(".workspace-app-pane")
        .frameLocator("iframe[data-mounted-app-frame]")
        .frameLocator("iframe")
        .getByRole("button", { name: "Try again" })
        .waitFor()
      await page.mouse.move(900, 500)
      await page.waitForTimeout(400)
    },
    sources: [...appPaneSources, "packages/nessa-client/examples/side-chat/index.html"],
  },
  {
    name: "app-pane-narrow",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 940, height: 700 },
    open: (page) => openAppPane(page, "Results of the spring"),
    sources: appPaneSources,
  },
  {
    name: "app-home",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await appHome(page)
    },
    sources: appHomeSources,
  },
  {
    name: "app-home-no-sidebar",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await appHome(page)
      await page.keyboard.press("ControlOrMeta+B")
    },
    sources: appHomeSources,
  },
  {
    name: "issues-app-alone",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await issuesLayout(page)
      await openAppPane(page, "Student workspace")
      await page.locator(".workspace-app-pane .workspace-pane-header").hover()
    },
    sources: [...appPaneSources, "src/desktop/issues/ui/project-page.css"],
  },
  {
    name: "project-app-pane",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await issuesLayout(page)
      await page
        .locator(".issues-side")
        .getByText("desktop-app", { exact: true })
        .first()
        .click()
      await page.locator(".project-page").waitFor()
      await openAppPane(page, "Student workspace")
    },
    sources: [...appPaneSources, "src/desktop/installed-apps/ui/open-app-beside.tsx"],
  },
  {
    name: "terminal-pane",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: (page) => openTerminal(page, ".workspace-chat"),
    sources: terminalSources,
  },
  {
    name: "project-terminal-tab",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await issuesLayout(page)
      await page
        .locator(".issues-side")
        .getByText("desktop-app", { exact: true })
        .first()
        .click()
      await page.locator(".project-page").waitFor()
      await openTerminal(page, ".project-page")
    },
    sources: [...terminalSources, "src/desktop/issues/ui/project-page.css"],
  },
  {
    name: "issues-sidebar",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await issuesLayout(page)
      await page.locator(".issues-side-new").first().click()
      await page.locator(".issues-side-row[data-space]").first().hover()
      await page.waitForTimeout(400)
    },
    check: (page) =>
      page.evaluate(() => {
        const centres = [...document.querySelectorAll(".issues-side-slot > *")].map(
          (mark) => {
            const box = mark.getBoundingClientRect()
            return (box.left + box.right) / 2
          },
        )
        const spread = Math.max(...centres) - Math.min(...centres)
        return spread <= 0.5
          ? []
          : [`the sidebar's icons and project badges are centred ${spread} px apart`]
      }),
    sources: [
      "src/desktop/issues/ui/issues-sidebar.",
      "src/desktop/issues/ui/general-tabs.tsx",
      "src/desktop/ui/app-face/",
    ],
  },
  {
    name: "issues-project-menu",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await issuesLayout(page)
      await page
        .locator(".issues-side .issues-side-row", { hasText: "desktop-app" })
        .first()
        .click({ button: "right" })
      await page.getByRole("menuitem", { name: "Project settings…" }).waitFor()
    },
    sources: ["src/desktop/issues/ui/project-menu.tsx", "src/desktop/ui/menu/"],
  },
  {
    name: "issues-project-settings",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await issuesLayout(page)
      await page
        .locator(".issues-side .issues-side-row", { hasText: "desktop-app" })
        .first()
        .click({ button: "right" })
      await page.getByRole("menuitem", { name: "Project settings…" }).click()
      await page.getByRole("dialog").waitFor()
    },
    sources: ["src/desktop/workspace/ui/channel-settings/"],
  },
  {
    name: "project-settings-access",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await advancedMode(page)
      await projectSettings(page, "brand-site")
      await page.locator('[data-channel-settings-tab="access"]').click()
      await page.locator("[data-project-access]").waitFor()
    },
    sources: [
      "src/desktop/workspace/ui/channel-settings/",
      "src/desktop/teams/ui/project-access.tsx",
      "src/desktop/teams/ui/people-section.tsx",
    ],
  },
  {
    name: "project-settings-switch-place",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await projectSettings(page, "desktop-app")
      await page.locator('[data-channel-place="cloud"]').click()
      await page.locator("[data-place-confirm]").waitFor()
    },
    sources: ["src/desktop/workspace/ui/channel-settings/"],
  },
  {
    name: "project-settings-who-does-what",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await advancedMode(page)
      await projectSettings(page, "desktop-app")
      await page.locator('[data-channel-settings-tab="steps"]').click()
      await page.locator("[data-step-agent]").first().waitFor()
    },
    sources: [
      "src/desktop/workspace/ui/channel-settings/",
      "src/desktop/ui/catalogue-model-picker.tsx",
    ],
  },
  {
    name: "chat-menu-plugin-commands",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await page.locator("[data-session-row]").first().click({ button: "right" })
      await page.locator("[data-chat-commands]").first().waitFor()
    },
    sources: [
      "src/desktop/workspace/ui/chat-commands.tsx",
      "src/desktop/workspace/ui/session-actions.tsx",
      "src/desktop/workspace/ui/copy-link.tsx",
    ],
  },
  {
    name: "chat-header-plugin-button",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await page.evaluate(() =>
        localStorage.setItem(
          "nessa.desktop.plugin-commands",
          JSON.stringify([
            {
              appId: "lab-notes",
              command: "note",
              button: true,
              shortcut: { code: "KeyY", command: true, shift: true },
            },
          ]),
        ),
      )
      await reloadedInTheme(page)
      await page.locator("[data-session-row]").first().click()
      await page.mouse.move(900, 500)
      await page.locator("[data-chat-command-button]").first().focus()
    },
    sources: [
      "src/desktop/installed-apps/ui/use-chat-commands.ts",
      "src/desktop/workspace/ui/chat-commands.tsx",
      "src/desktop/workspace/ui/panes/pane-header.tsx",
    ],
  },
  {
    name: "issues-chat-menu-plugin-commands",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await issuesLayout(page)
      await page.locator(".issues-side-new").click()
      const box = page.getByPlaceholder("Ask anything or enter a web address")
      await box.fill("Tidy the release notes")
      await box.press("Enter")
      const row = page.locator(".issues-side-row[data-space]").first()
      await row.waitFor()
      for (let tries = 0; tries < 20; tries += 1) {
        await row.click({ button: "right" })
        const names = await page.getByRole("menuitem").allTextContents()
        const commands = await page
          .locator("[data-chat-commands] [role=menuitem]")
          .allTextContents()
        if (commands.length > 0) {
          if (names.slice(-commands.length).join() !== commands.join())
            throw new Error(`a plugin's command comes before ${names.at(-1)}`)
          return
        }
        await page.keyboard.press("Escape")
        await page.waitForTimeout(500)
      }
      throw new Error("the new chat's menu has no plugin commands")
    },
    sources: [
      "src/desktop/workspace/ui/chat-commands.tsx",
      "src/desktop/issues/ui/general-tabs.tsx",
    ],
  },
  ...handoverScreens,
  ...chatPlaceScreens,
  ...appChatsScreens,
  ...companionScreens,
  ...linkedFolderScreens,
  {
    name: "chat-image-tile",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openArtifactChat(page)
      await sketchPicture(page).first().scrollIntoViewIfNeeded()
      await page.waitForTimeout(600)
    },
    sources: chatImageSources,
  },
  {
    name: "chat-quote-chip",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      const prose = page.locator('[data-role="agent"] .workspace-message-body p').first()
      await prose.waitFor()
      await prose.evaluate((node) => {
        const text = [...node.childNodes].find(
          (child) =>
            child.nodeType === Node.TEXT_NODE && (child.textContent ?? "").length > 24,
        )
        if (!text) throw new Error("no reply words to select")
        const range = node.ownerDocument.createRange()
        range.setStart(text, 0)
        range.setEnd(text, Math.min(40, text.textContent.length))
        const selection = node.ownerDocument.getSelection()
        selection.removeAllRanges()
        selection.addRange(range)
        node.dispatchEvent(new PointerEvent("pointerup", { bubbles: true }))
      })
      const pill = page.locator("[data-quote-selection]")
      await pill.getByRole("button", { name: "Comment", exact: true }).click()
      await pill
        .getByRole("textbox", { name: "Comment on the selection" })
        .fill("Why this order?")
      await pill.getByRole("button", { name: "Add to message" }).click()
      await page.locator(".desktop-composer-quote .desktop-quote-chip").first().click()
      await page.locator("[data-quote-card]").waitFor()
      await page.waitForTimeout(400)
    },
    sources: [
      "src/desktop/ui/composer-quotes.",
      "src/desktop/ui/quote-card.",
      "src/desktop/workspace/ui/transcript/quote-selection.",
    ],
  },
  {
    name: "chat-image-view",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openArtifactChat(page)
      await sketchPicture(page).first().click()
      await page
        .locator('[data-image-view] [data-slot="file-preview-image"] img')
        .waitFor()
      await page.waitForTimeout(600)
    },
    sources: chatImageSources,
  },
  {
    name: "artifact-document",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openArtifactChat(page)
      await page.locator("[data-artifact-chip]").first().click()
      await page.locator(".nessa-document-content").first().waitFor()
      await page.waitForTimeout(600)
    },
    sources: artifactSources,
  },
  ...["together", "away", "closed"].map((liveDoc) => ({
    name: `live-document-${liveDoc}`,
    page: `/desktop.html?cloud=doc-live&liveDoc=${liveDoc}`,
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-artifact-chip]:has-text("Lisbon notes")').first().click()
      await page
        .locator(liveDoc === "closed" ? ".artifact-pane-note" : ".nessa-document-content")
        .first()
        .waitFor()
      await page.waitForTimeout(1500)
    },
    sources: liveDocumentSources,
  })),
  {
    name: "artifact-comments",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openArtifactChat(page)
      await page.locator("[data-artifact-chip]").first().click()
      await page.locator(".nessa-document-content").first().waitFor()
      await page
        .locator("[data-artifact-view]")
        .getByRole("button", { name: "Comments", exact: true })
        .click()
      await page.locator(".artifact-comments").waitFor()
      await page.waitForTimeout(600)
    },
    sources: artifactSources,
  },
  {
    name: "artifact-thread-asks",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openArtifactChat(page)
      await page.locator("[data-artifact-chip]").first().click()
      await page.locator(".nessa-document-content").first().waitFor()
      await page
        .locator("[data-artifact-view]")
        .getByRole("button", { name: "Comments", exact: true })
        .click()
      const thread = page.locator(".artifact-thread").first()
      await thread.getByText("Edited · v2").waitFor()
      await thread.hover()
      await page.waitForTimeout(600)
    },
    sources: [
      "src/desktop/workspace/ui/artifacts/artifact-comments.tsx",
      "src/desktop/workspace/model/artifact-thread-asks.ts",
    ],
  },
  {
    name: "chat-thread-ask",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openArtifactChat(page)
      const folded = page.locator("[data-thread-ask]").first()
      await folded.scrollIntoViewIfNeeded()
      await folded.getByRole("button", { name: /Comment on/ }).click()
      await folded.getByRole("button", { name: "Open the thread" }).waitFor()
      await page.waitForTimeout(600)
    },
    sources: ["src/desktop/workspace/ui/transcript/thread-ask-row.tsx"],
  },
  {
    name: "chat-linked-words",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openArtifactChat(page)
      const link = page.locator("[data-chat-link]").first()
      await link.scrollIntoViewIfNeeded()
      await link.hover()
      await page.waitForTimeout(300)
    },
    sources: ["src/desktop/workspace/ui/transcript/chat-pill."],
  },
  {
    name: "chat-message-link",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openArtifactChat(page)
      const link = page
        .locator('.workspace-message[data-role="agent"] [data-copy-message-link]')
        .last()
      await link.hover()
      await page.waitForTimeout(300)
    },
    sources: [
      "src/desktop/workspace/ui/transcript/message-link.",
      "src/desktop/ui/use-copy.ts",
    ],
  },
  {
    name: "artifact-title-selection",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openArtifactChat(page)
      await page.locator("[data-artifact-chip]").first().click()
      const title = page.locator(".nessa-document-content h1").first()
      await title.waitFor()
      const box = await title.boundingBox()
      await page.mouse.move(box.x + 4, box.y + box.height / 2)
      await page.mouse.down()
      await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2, { steps: 4 })
      await page.mouse.up()
      await page.locator(".artifact-selection-actions[data-below]").waitFor()
      await page.waitForTimeout(300)
    },
    sources: ["src/desktop/workspace/ui/artifacts/artifact-comments.tsx"],
  },
  {
    name: "artifact-page",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openArtifactChat(page)
      await page.locator('[data-artifact-chip="unlock-flow.html"]').first().click()
      await page
        .locator("[data-artifact-frame], [data-artifact-page-unavailable]")
        .first()
        .waitFor()
      await page.waitForTimeout(600)
    },
    sources: artifactSources,
  },
  {
    name: "artifact-dashboard",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openDashboardChat(page)
      await page.waitForTimeout(600)
    },
    sources: [
      `${ARTIFACTS}dashboard/`,
      `${ARTIFACTS}artifact-chip.tsx`,
      `${ARTIFACTS}artifact-glyph.tsx`,
    ],
  },
  {
    name: "artifact-dashboard-trace",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openDashboardChat(page)
      await page.locator("[data-dashboard-tile] [data-traced]").first().click()
      await page.locator("[data-dashboard-trace]").waitFor()
      await page.waitForTimeout(600)
    },
    sources: [`${ARTIFACTS}dashboard/`],
  },
  {
    name: "artifact-outputs",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openArtifactChat(page)
      await page.locator("[data-artifact-chip]").first().click()
      await page.locator(".nessa-document-content").first().waitFor()
      await page.locator('[data-slot="focus-view-actions"] button').first().click()
      await page.getByRole("menuitem", { name: "Show in Outputs" }).click()
      await page.locator("[data-output-row]").first().waitFor()
      await page.waitForTimeout(600)
    },
    sources: artifactSources,
  },
  {
    name: "workspace",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    sources: [
      "src/desktop/main.tsx",
      "src/desktop/styles.css",
      "src/desktop/ui/ambient-light.tsx",
      "src/desktop/ui/column-header.",
      "src/desktop/ui/composer.tsx",
      "src/desktop/ui/desktop-window.tsx",
      "src/desktop/ui/icon-button.",
      "src/desktop/ui/icons/",
      "src/desktop/ui/identity.",
      "src/desktop/ui/list-row.",
      "src/desktop/ui/pill-ink.css",
      "src/desktop/ui/resize-edge.",
      "src/desktop/workspace/ui/chrome/",
      "src/desktop/workspace/ui/layouts/",
      "src/desktop/workspace/ui/panes/",
      "src/desktop/workspace/ui/session-",
      "src/desktop/workspace/ui/source-list/",
      "src/desktop/workspace/ui/transcript/",
      "src/desktop/workspace/ui/tray/",
      "src/desktop/workspace/ui/workspace-frame.tsx",
      "src/conversation/ui/",
      "src/styles.css",
      "src/main.tsx",
      "desktop.html",
      "nessa-ui-revision",
    ],
  },
  {
    name: "workspace-switcher",
    page: "/desktop.html?workspace-preview=switcher",
    ready: "[data-workspace-switcher]",
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator("[data-workspace-switcher]").click()
      await page.locator("[data-workspace-switcher-menu]").waitFor()
    },
    sources: [
      "src/desktop/workspace/ui/active-workspace-context.tsx",
      "src/desktop/workspace/ui/workspace-switcher.",
    ],
  },
  {
    name: "workspace-first-launch",
    page: "/desktop.html?workspace-preview=first-launch",
    ready: '[data-cover="workspace-first-launch"]',
    size: { width: 1440, height: 900 },
    sources: [
      "src/desktop/workspace/ui/active-workspace-context.tsx",
      "src/desktop/workspace/ui/workspace-first-launch.",
    ],
  },
  {
    name: "join-organization-dialog",
    page: "/desktop.html?workspace-preview=switcher",
    ready: "[data-workspace-switcher]",
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.evaluate(() =>
        window.dispatchEvent(new Event("nessa:join-organization")),
      )
      await page.locator(".organization-card-art svg").waitFor()
    },
    sources: joinCardSources,
  },
  {
    name: "join-organization-sign-in",
    page: "/desktop.html?workspace-preview=switcher",
    ready: "[data-workspace-switcher]",
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.route("https://acme.example.test/.well-known/nessa-identity", (route) =>
        route.fulfill({
          status: 200,
          headers: { "access-control-allow-origin": "*" },
          contentType: "application/json",
          body: JSON.stringify({
            issuer: "https://idp.example.test",
            clientId: "nessa-desktop",
            audience: "nessa-desktop",
            scopes: ["openid"],
          }),
        }),
      )
      await page.evaluate(() =>
        window.dispatchEvent(new Event("nessa:join-organization")),
      )
      await page
        .locator("[data-organization-address]")
        .fill("https://acme.example.test/invite/abc")
      await page.locator('[data-organization-action="check"]').click()
      await page.locator('[data-organization-action="sign-in"]').waitFor()
    },
    sources: joinCardSources,
  },
  {
    name: "join-organization-first-launch",
    page: "/desktop.html?workspace-preview=first-launch",
    ready: '[data-cover="workspace-first-launch"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-first-launch-choice="organization"]').click()
      await page.locator(".organization-card-art svg").waitFor()
    },
    sources: [...joinCardSources, "src/desktop/workspace/ui/workspace-first-launch."],
  },
  {
    name: "long-chat",
    page: `/desktop.html${seededSearch(longChatSpec)}`,
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator(selectorFor.sessionListRowFor("load-00000")).click()
      const scroller = page.locator(css.transcript)
      await scroller.waitFor()
      await page.locator(css.message).first().waitFor()
      await scroller.evaluate((element) => {
        element.scrollTop = Math.max(0, element.scrollTop - element.clientHeight * 3)
      })
      await page.waitForTimeout(300)
      const box = await scroller.boundingBox()
      if (box) await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2)
    },
    sources: [
      "src/desktop/workspace/ui/transcript/",
      "src/desktop/workspace/adapters/in-memory/seeded-workspace.ts",
      "nessa-ui-revision",
    ],
  },
  {
    name: "run-blocks",
    page: `/desktop.html${seededSearch({ ...longChatSpec, unreadTurns: undefined })}&commands`,
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator(selectorFor.sessionListRowFor("load-00000")).click()
      const blocks = page.locator("[data-run-block]")
      await blocks.nth(1).locator("[data-run-button]").click()
      await blocks.nth(1).locator("[data-run-fold]").click()
      await blocks.nth(1).locator("[data-run-output]").waitFor()
      await page.locator(css.transcript).evaluate((element) => {
        element.scrollTop = element.scrollHeight
      })
      await page.waitForTimeout(300)
    },
    sources: [
      "src/desktop/workspace/ui/transcript/run-block.",
      "src/desktop/workspace/ui/terminals/terminal-view.tsx",
      "src/desktop/seeded-window.ts",
    ],
  },
  ...[
    ["plan-in-chat", "top"],
    ["plan-in-chat-unfolded", "unfold"],
    ["plan-pill", "end"],
  ].map(([name, view]) => ({
    name,
    page: `/desktop.html${seededSearch({ ...longChatSpec, unreadTurns: undefined })}&plan`,
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator(selectorFor.sessionListRowFor("load-00000")).click()
      const scroller = page.locator(css.transcript)
      await scroller.waitFor()
      await page.locator(css.message).first().waitFor()
      if (view === "end") {
        await scroller.evaluate((element) => {
          element.scrollTop = element.scrollHeight
        })
        await page.locator('[data-slot="tray-item"][data-value="plan"]').waitFor()
      } else {
        const card = page.locator("[data-plan-in-chat]")
        await card.scrollIntoViewIfNeeded()
        if (view === "unfold") await card.locator('[data-slot="plan-steps-more"]').click()
      }
      const box = await scroller.boundingBox()
      if (box) await page.mouse.move(box.x + box.width / 2, box.y + 8)
      await page.waitForTimeout(300)
    },
    check: async (page) => {
      if (view === "end") return []
      const glyph = page.locator(
        '[data-plan-in-chat] [data-slot="plan-step-glyph"][data-status="in_progress"]',
      )
      const durations = () =>
        glyph.evaluate((node) =>
          node.getAnimations({ subtree: true }).map((a) => a.effect.getTiming().duration),
        )
      const active = await durations()
      await page.emulateMedia({ reducedMotion: "reduce" })
      const reduced = await durations()
      return [
        ...(active.length === 1 && active[0] === 1800
          ? []
          : [`Expected one 1800 ms plan rotation, got [${active}]`]),
        ...(reduced.length ? ["Plan step still moves with reduced motion"] : []),
      ]
    },
    sources: [
      "src/desktop/seeded-window.ts",
      "src/desktop/workspace/ui/transcript/plan-in-chat.tsx",
      "src/desktop/workspace/ui/transcript/plan-in-chat.css",
      "src/desktop/workspace/ui/transcript/transcript.css",
      "src/desktop/workspace/ui/transcript/message.tsx",
      "src/desktop/workspace/ui/tray/chat-tray.tsx",
      "src/desktop/workspace/ui/tray/chat-tray.css",
      "nessa-ui-revision",
    ],
  })),
  {
    name: "named-file-nudge",
    page: `/desktop.html${seededSearch({ ...longChatSpec, unreadTurns: undefined })}&nudge`,
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator(selectorFor.sessionListRowFor("load-00000")).click()
      const line = page.locator('[data-role="nudge"]')
      await line.waitFor()
      await line.scrollIntoViewIfNeeded()
      const box = await page.locator(css.transcript).boundingBox()
      if (box) await page.mouse.move(box.x + box.width / 2, box.y + 8)
      await page.waitForTimeout(300)
    },
    sources: [
      "src/desktop/seeded-window.ts",
      "src/desktop/workspace/ui/transcript/message.tsx",
      "src/desktop/workspace/ui/transcript/chat-pill.css",
      "src/conversation/model/named-file-nudge.ts",
      "nessa-ui-revision",
    ],
  },
  {
    name: "team-chat-profile",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page
        .locator(`${css.sidebar} nav`)
        .getByText("brand-site", { exact: true })
        .first()
        .click()
      await page.keyboard.press(keys.newSession)
      await page.locator("[data-profile-picker]").first().click()
      await page.locator("[data-profile]").first().waitFor()
    },
    sources: [
      "src/desktop/ui/composer-profile-picker.tsx",
      "src/desktop/ui/home.tsx",
      "src/desktop/workspace/adapters/in-memory/",
    ],
  },
  ...secretScreens,
  {
    name: "composer-pills",
    page: "/desktop.html",
    ready: ".desktop-composer [data-composer-field][contenteditable=true]",
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page
        .locator(".desktop-composer [data-composer-field][contenteditable=true]")
        .first()
        .click()
      await page.keyboard.type(
        "/code-review @src/composer.tsx against https://github.com/nessalabs/nessa-agent/pull/2430 please",
      )
      await page.locator("[data-chip-id]").nth(2).waitFor()
      await page.waitForTimeout(400)
    },
    sources: ["src/desktop/ui/composer-editor", "src/desktop/ui/composer-field."],
  },
  {
    name: "composer-menu",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator(".desktop-composer-more").first().click()
      await page.locator('[role="menu"][data-state="open"]').waitFor()
    },
    sources: ["src/desktop/ui/menu/"],
  },
  {
    name: "settings",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.keyboard.press(keys.settings)
      await page.locator(css.settings).waitFor()
    },
    sources: [
      "src/desktop/settings/ui/appearance-tab.tsx",
      "src/desktop/settings/ui/settings-controls.tsx",
      "src/desktop/settings/ui/settings-layout.tsx",
      "src/desktop/settings/ui/settings-masthead.tsx",
      "src/desktop/settings/ui/settings-section.tsx",
      "src/desktop/settings/ui/settings-surface.tsx",
      "src/desktop/settings/ui/settings-tabs.tsx",
      "src/desktop/settings/ui/settings-view.tsx",
      "src/desktop/settings/ui/settings.css",
    ],
  },
  {
    name: "settings-decisions",
    page: "/settings-preview.html?view=decisions",
    ready: "[data-auto-pick-amount]:enabled",
    size: { width: 1440, height: 900 },
    open: async (page) => {
      const wait = page.locator("[data-auto-pick-amount]")
      await wait.fill("0")
      await wait.press("Enter")
      await page.locator(".settings-decisions-problem").waitFor()
    },
    sources: [
      "settings-preview.html",
      "src/desktop/settings/fixture/preview.tsx",
      "src/desktop/settings/ui/decision-settings-rows.tsx",
      "src/desktop/settings/model/decision-wait",
      "src/desktop/ui/choice-menu.",
    ],
  },
  ...[
    { name: "claude", label: "Claude" },
    { name: "codex", label: "Codex" },
    { name: "kiro", label: "Kiro" },
    { name: "kiro", label: "Kiro", key: true },
  ].map(({ name, label, key }) => ({
    name: key ? `agent-setup-${name}-key` : `agent-setup-${name}`,
    page: `/home-setup-preview.html?agent=${name}`,
    ready: `[aria-label="${label} setup"]`,
    size: { width: 1280, height: 860 },
    open: async (page) => {
      if (!key) return
      await page.getByRole("button", { name: "Use an API key instead" }).click()
      await page.getByLabel(`${label} setup`).locator("input").first().waitFor()
    },
    sources: [
      "home-setup-preview.html",
      "src/desktop/fixture/home-setup-preview.tsx",
      "src/onboarding/ui/selected-agent-setup.tsx",
      "src/onboarding/ui/agent-api-key-form.tsx",
      "src/onboarding/model/setup-frame.ts",
      "src/provider-authentication/ui/agent-action-card.",
      "src/provider-authentication/ui/agent-mark-card.",
      "src/provider-authentication/ui/sign-in-light.tsx",
    ],
  })),
  ...[
    "setup",
    "setup-long",
    "setup-code",
    "unlock",
    "unlock-code",
    "waiting",
    "key-missing",
    "new-password",
    "unavailable",
    "change",
    "change-code",
    "change-finished",
  ].map((view) => ({
    name: `vault-${view}`,
    page: `/vault-preview.html?view=${view}`,
    ready: ".vault-dialog",
    size: { width: 760, height: 560 },
    sources: ["vault-preview.html", "src/vault/fixture/", "src/vault/ui/"],
  })),
  {
    name: "permission-guide",
    page: "/grant-preview.html",
    ready: "[data-grant-ghost]",
    size: { width: 440, height: 1100 },
    sources: [
      "grant-preview.html",
      "grant.html",
      "src/desktop/fixture/grant-preview.tsx",
      "src/desktop/permissions/ui/grant-guide.tsx",
      "src/desktop/permissions/ui/grant.css",
      "src/desktop/permissions/ui/drag-picture.ts",
      "src/desktop/permissions/page/main.tsx",
    ],
  },
  ...["claude", "codex"].map((name) => ({
    name: `sign-in-card-${name}`,
    page: `/sign-in-card-preview.html?agent=${name}`,
    ready: ".provider-sign-in",
    size: { width: 760, height: 200 },
    sources: [
      "sign-in-card-preview.html",
      "src/desktop/fixture/sign-in-card-preview.tsx",
      "src/provider-authentication/ui/provider-sign-in.tsx",
      "src/provider-authentication/ui/agent-mark-card.",
      "src/provider-authentication/ui/agent-action-card.",
      "src/provider-authentication/ui/sign-in-light.tsx",
    ],
  })),
  {
    name: "composer-tray",
    page: "/tray-preview.html",
    ready: "[data-composer-tray-trigger]",
    size: { width: 420, height: 760 },
    open: async (page) => {
      await page.locator("[data-composer-tray-trigger]").click()
      const tray = page.locator('.nessa-composer-tray[role="dialog"]')
      await tray.waitFor()
      await tray.evaluate(() =>
        Promise.all(document.getAnimations().map((animation) => animation.finished)),
      )
    },
    sources: [
      "tray-preview.html",
      "src/panel/fixture/tray-preview.tsx",
      "src/panel/ui/composer-tray.tsx",
      "src/panel/ui/app.tsx",
    ],
  },
  ...[
    "queue",
    "folded",
    "listening",
    "filled",
    "held",
    "transcript",
    "rethink",
    "why",
    "offer",
    "overview",
    "overview-filter",
    "overview-project",
    "overview-gateway",
    "overview-own",
    "helper-change",
    "folder",
    "folder-chosen",
    "folder-typed",
    "folder-sending",
  ].map((state) => ({
    name: `decisions-preview-${state}`,
    page: `/decisions-preview.html?state=${state}`,
    ready: "html[data-preview-ready]",
    size: { width: 1280, height: 820 },
    sources: [
      "decisions-preview.html",
      "src/desktop/workspace/fixture/decisions-preview.tsx",
      "src/desktop/workspace/ui/decisions/decisions-view.tsx",
      "src/desktop/workspace/ui/decisions/decisions-view.css",
      "src/desktop/workspace/ui/decisions/decisions-v2.css",
      "src/desktop/workspace/ui/decisions/decisions-overview.tsx",
      "src/desktop/workspace/ui/decisions/decisions-talk.tsx",
      "src/desktop/workspace/ui/decisions/decision-reason.tsx",
      "src/desktop/workspace/ui/decisions/decisions-helper.tsx",
      "src/desktop/workspace/ui/decisions/decision-pill.tsx",
      "src/desktop/workspace/ui/decisions/decision-doc.tsx",
      "src/desktop/workspace/ui/decisions/folder-answer.tsx",
      "src/desktop/workspace/ui/decisions/decision-ports.tsx",
      "src/desktop/workspace/ui/decisions/show-anyway.tsx",
    ],
  })),
  {
    name: "decisions-preview-overview-project-narrow",
    page: "/decisions-preview.html?state=overview-project-narrow",
    ready: "html[data-preview-ready]",
    size: { width: 380, height: 820 },
    open: (page) =>
      page
        .locator("[data-decisions-recent-show-anyway]")
        .evaluate((button) => button.scrollIntoView({ block: "center" })),
    sources: [
      "src/desktop/workspace/ui/decisions/decisions-overview.tsx",
      "src/desktop/workspace/ui/decisions/decisions-v2.css",
      "src/desktop/workspace/ui/decisions/show-anyway.tsx",
    ],
  },
  ...["waiting", "screening"].map((state) => ({
    name: `panel-ask-${state}`,
    page: `/tray-preview.html?ask=${state}`,
    ready: "[data-owner-ask]",
    size: { width: 420, height: 760 },
    sources: [
      "src/panel/fixture/tray-preview.",
      "src/panel/ui/owner-ask.tsx",
      "src/conversation/ui/owner-ask-card.",
    ],
  })),
  {
    name: "chat-ask-screening",
    page: `/desktop.html${seededSearch({ ...longChatSpec, unreadTurns: undefined })}&screening`,
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator(selectorFor.sessionListRowFor("load-00000")).click()
      await page.locator("[data-owner-ask-screening]").waitFor()
      const box = await page.locator(css.transcript).boundingBox()
      if (box) await page.mouse.move(box.x + box.width / 2, box.y + 8)
      await page.waitForTimeout(600)
    },
    sources: [
      "src/desktop/seeded-window.ts",
      "src/desktop/workspace/ui/transcript/owner-ask.",
    ],
  },
  {
    name: "chat-decisions-returned",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator("[data-chat-context-button]").click()
      await page.locator('[data-chat-context-open="decisions"]').click()
      const dialog = page.locator("[data-decisions-dialog]")
      await dialog.locator('[data-filter="decided"]').click()
      await dialog.locator('[data-decision="panes-gap"] button').click()
      await dialog.locator("[data-decision-show-anyway]").waitFor()
      await page.waitForTimeout(600)
    },
    check: (page) =>
      page.locator("[data-returned]").evaluate((banner) => {
        const button = banner.querySelector("[data-decision-show-anyway]")
        const words = document.createRange()
        words.selectNodeContents(button)
        const gap =
          words.getBoundingClientRect().left -
          banner.querySelector("b").getBoundingClientRect().left
        return Math.abs(gap) <= 0.5
          ? []
          : [`Show me anyway starts ${gap} px from the banner's text edge`]
      }),
    sources: [
      "src/desktop/workspace/ui/chat-views/chat-decisions.",
      "src/desktop/workspace/ui/decisions/show-anyway.tsx",
    ],
  },
  ...["page", "modal"].map((place) => ({
    name: `decisions-${place}`,
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.evaluate(
        (from) =>
          window.dispatchEvent(
            new CustomEvent("nessa:open-decisions", { detail: from ? { from } : {} }),
          ),
        place === "modal" ? "chat" : undefined,
      )
      await page
        .locator(`[data-decisions-view][data-place="${place}"] [data-decision-pill]`)
        .waitFor()
    },
    sources: [
      "src/desktop/workspace/ui/decisions/decision-doc.tsx",
      "src/desktop/workspace/ui/decisions/decision-pill.tsx",
      "src/desktop/workspace/ui/decisions/decisions-opening.tsx",
      "src/desktop/workspace/ui/decisions/decisions-view.tsx",
      "src/desktop/workspace/ui/decisions/decisions-view.css",
      "src/desktop/workspace/ui/decisions/decisions-accent.css",
      "src/desktop/workspace/ui/source-list/decisions-row.tsx",
    ],
  })),
  ...[
    ["crashed", "inline"],
    ["crashed", "overlay"],
    ["unloaded", "inline"],
  ].map(([state, place]) => ({
    name: `surface-failure-${state}-${place}`,
    page: `/surface-failure-preview.html?state=${state}&place=${place}`,
    ready: "[data-surface-load]",
    size: { width: 1100, height: 760 },
    sources: [
      "surface-failure-preview.html",
      "src/desktop/lazy/surface-failure-preview.tsx",
      "src/desktop/lazy/surface-failure-card.tsx",
      "src/desktop/lazy/lazy-surface.states.tsx",
      "src/desktop/lazy/lazy-surface.tsx",
      "src/desktop/lazy/lazy-surface.css",
      "src/desktop/ui/copy-error-details.tsx",
    ],
  })),
  {
    name: "settings-terminal-overflow",
    page: "/settings-preview.html?view=terminal-overflow",
    ready: ".settings",
    size: { width: 1280, height: 900 },
    open: async (page) => {
      await page.getByText("Older kept programs are hidden.", { exact: true }).waitFor()
      await page
        .getByText("Older kept programs are hidden.", { exact: true })
        .scrollIntoViewIfNeeded()
    },
    sources: ["src/desktop/settings/ui/terminal-resume-rows.tsx"],
  },
  {
    name: "settings-environments",
    page: "/settings-preview.html?view=environments",
    ready: "[data-settings-environment]",
    size: { width: 1280, height: 900 },
    sources: [
      "src/desktop/settings/fixture/environments-fixture.ts",
      "src/desktop/settings/fixture/preview.tsx",
      "src/desktop/settings/ui/chat-tab.tsx",
      "src/desktop/settings/ui/decision-settings-rows.tsx",
      "src/desktop/settings/ui/environment-context.tsx",
      "src/desktop/settings/ui/environment-notes.tsx",
      "src/desktop/settings/ui/environment-picker.tsx",
      "src/desktop/settings/ui/nessa-reply-style.tsx",
      "src/desktop/settings/ui/reply-style-control.tsx",
      "src/desktop/settings/ui/settings-controls.tsx",
      "src/desktop/settings/ui/settings-layout.tsx",
      "src/desktop/settings/ui/settings-masthead.tsx",
      "src/desktop/settings/ui/settings.css",
      "src/desktop/ui/choice-menu.tsx",
    ],
  },
  {
    name: "settings-environments-missed",
    page: "/settings-preview.html?view=environments",
    ready: "[data-settings-environment]",
    size: { width: 700, height: 800 },
    open: async (page) => {
      await page.locator('[data-setting="auto-pick"] [data-choice-trigger]').click()
      await page
        .getByRole("menuitemradio", { name: "Pick after a wait", exact: true })
        .click()
      await page.getByText("Acme missed this change.").first().waitFor()
    },
    sources: [
      "src/desktop/settings/ui/decision-settings-rows.tsx",
      "src/desktop/settings/ui/environment-notes.tsx",
      "src/desktop/settings/ui/settings-layout.tsx",
    ],
  },
  {
    name: "settings-environments-sidebar-hidden",
    page: "/settings-preview.html?view=environments",
    ready: "[data-settings-environment]",
    size: { width: 1280, height: 900 },
    open: async (page) => {
      await page.getByRole("button", { name: /^Hide Sidebar/ }).click()
      await page.getByRole("button", { name: "Close Settings" }).waitFor()
    },
    sources: [
      "src/desktop/settings/ui/settings-layout.tsx",
      "src/desktop/settings/ui/settings.css",
    ],
  },
  {
    name: "settings-environments-one",
    page: "/settings-preview.html?view=environments-accounts",
    ready: "[data-settings-environment]",
    size: { width: 1280, height: 900 },
    sources: [
      "src/desktop/settings/ui/environment-context.tsx",
      "src/desktop/settings/ui/environment-picker.tsx",
    ],
  },
  {
    name: "settings-accounts-usage",
    page: "/settings-preview.html?view=accounts&directory=listed&cloud=limits-usage",
    ready: '[data-cloud-usage="read"]',
    size: { width: 1280, height: 900 },
    sources: [
      "settings-preview.html",
      "src/desktop/settings/fixture/preview.tsx",
      "src/desktop/settings/ui/accounts-tab.tsx",
      "src/desktop/settings/ui/cloud-usage.",
      "src/desktop/settings/ui/nessa-cloud-row.",
    ],
  },
  ...[
    { name: "settings-who-can-unlock", cloud: "servers-allowed" },
    {
      name: "settings-account-outage",
      cloud: "limits-usage&cloudWeather=outage",
      ready: ".cloud-error-code",
    },
    {
      name: "settings-account-not-yours",
      cloud: "account-not-yours",
      open: async (page) => {
        await page.locator("[data-can-unlock] [data-choice-trigger]").click()
        await page.getByRole("menuitemradio", { name: "Only me" }).click()
        await page
          .getByText("Only the person who signed in here can change this.")
          .waitFor()
        await page.getByRole("menu").waitFor({ state: "hidden" })
      },
    },
    {
      name: "account-key-let-servers",
      cloud: "limits-usage",
      open: async (page) => {
        await page.locator("[data-can-unlock] [data-choice-trigger]").click()
        await page.getByRole("menuitemradio", { name: "Me and Nessa" }).click()
        await page.locator("[data-let-servers-unlock]").waitFor()
      },
    },
    { name: "settings-things-locked", cloud: "library-new-computer" },
    {
      name: "account-key-ask",
      cloud: "library-new-computer",
      open: async (page) => {
        await page.getByRole("button", { name: "Open them…" }).click()
        await page.locator('[data-account-key-opening="ask"]').waitFor()
      },
    },
    {
      name: "account-key-code",
      cloud: "library-new-computer",
      open: async (page) => {
        await page.getByRole("button", { name: "Open them…" }).click()
        await page.getByRole("button", { name: "Use recovery code" }).click()
        await page.getByLabel("Recovery code").fill("7KQM-0000")
        await page.getByRole("button", { name: "Open", exact: true }).click()
        await page.getByRole("alert").waitFor()
      },
    },
    {
      name: "account-key-compare",
      cloud: "library-new-computer",
      open: async (page) => {
        await page.getByRole("button", { name: "Open them…" }).click()
        await page.getByRole("button", { name: "Ask my devices" }).click()
        await page.locator('[data-account-key-opening="compare"]').waitFor()
      },
    },
    {
      name: "account-key-make-code",
      cloud: "library-offer&vault=no-code",
      ready: '[data-setting="cloud-sync"] [role="switch"]',
      open: async (page) => {
        await page.getByRole("switch", { name: "Sync my artifacts" }).click()
        await page.locator('[data-vault-code="shown"]').waitFor()
      },
    },
    {
      name: "account-key-not-made",
      cloud: "library-offer&vault=elsewhere",
      ready: '[data-setting="cloud-sync"] [role="switch"]',
      open: async (page) => {
        await page.getByRole("switch", { name: "Sync my artifacts" }).click()
        await page.locator("[data-account-key-step]").waitFor()
      },
    },
    {
      name: "account-key-replaced",
      cloud: "key-replaced",
      ready: '[data-account-key-replaced="ask"]',
    },
    {
      name: "account-key-take-back",
      cloud: "key-replaced",
      ready: '[data-account-key-replaced="ask"]',
      open: async (page) => {
        await page.getByRole("button", { name: "No, take it back" }).click()
        await page.getByLabel("Recovery code").fill("7KQM-0000")
        await page.getByRole("button", { name: "Take it back", exact: true }).click()
        await page.getByRole("alert").waitFor()
      },
    },
    {
      name: "settings-key-replaced",
      cloud: "key-replaced",
      ready: '[data-account-key-replaced="ask"]',
      open: async (page) => {
        await page.keyboard.press("Escape")
        await page.locator("[data-account-key-replaced]").waitFor({ state: "detached" })
      },
    },
    { name: "settings-new-code-waits", cloud: "key-new-code" },
    {
      name: "security-new-code-waits",
      cloud: "key-new-code",
      open: async (page) => {
        await page.getByRole("button", { name: "Security", exact: true }).click()
        await page.locator('[data-setting="new-recovery-code"]').waitFor()
      },
    },
    {
      name: "account-key-new-code",
      cloud: "key-new-code",
      open: async (page) => {
        await page.getByRole("button", { name: "Switch…" }).click()
        await page.locator('[data-new-recovery-code="old_code"]').waitFor()
      },
    },
    {
      name: "account-key-lost-code",
      cloud: "key-new-code",
      open: async (page) => {
        await page.getByRole("button", { name: "Switch…" }).click()
        await page.getByRole("button", { name: "I lost it" }).click()
        await page.locator('[data-new-recovery-code="lost"]').waitFor()
      },
    },
    {
      name: "account-key-computers",
      cloud: "limits-usage",
      open: async (page) => {
        await page.getByRole("button", { name: "See all…" }).click()
        await page.locator('[data-account-key-computers="list"]').waitFor()
      },
    },
    {
      name: "account-key-remove-computer",
      cloud: "limits-usage",
      open: async (page) => {
        await page.getByRole("button", { name: "See all…" }).click()
        await page.getByRole("button", { name: "Remove Mac mini" }).click()
        await page.getByLabel("Recovery code").fill("7KQM-0000")
        await page.getByRole("button", { name: "Remove", exact: true }).click()
        await page.getByRole("alert").waitFor()
      },
    },
    {
      name: "account-key-remove-phone",
      cloud: "limits-usage",
      open: async (page) => {
        await page.getByRole("button", { name: "See all…" }).click()
        await page.getByRole("button", { name: "Remove iPhone" }).click()
        await page
          .locator('[data-account-key-computers="remove"] button:enabled', {
            hasText: "Remove",
          })
          .waitFor()
      },
    },
    {
      name: "account-key-sign-out-too",
      cloud: "limits-usage",
      open: async (page) => {
        await page.getByRole("button", { name: "See all…" }).click()
        await page.getByRole("button", { name: "Remove Mac mini" }).click()
        await page.getByLabel("Recovery code").fill("7KQM-4TXD-91RA-VH3E")
        await page.getByRole("button", { name: "Remove", exact: true }).click()
        await page.locator('button:enabled:has-text("Sign out")').waitFor()
      },
    },
    {
      name: "account-key-approve",
      cloud: "library-approve",
      ready: "[data-account-key-approve]",
    },
    {
      name: "account-key-approve-locked",
      cloud: "library-approve&vault=locked",
      ready: "[data-account-key-approve]",
      open: async (page) => {
        await page.getByRole("button", { name: "Approve", exact: true }).click()
        await page.getByLabel("Password", { exact: true }).waitFor()
      },
    },
    {
      name: "settings-computer-asks",
      cloud: "library-approve",
      ready: "[data-account-key-approve]",
      open: async (page) => {
        await page.keyboard.press("Escape")
        await page.locator("[data-account-key-approve]").waitFor({ state: "detached" })
      },
    },
  ].map(({ name, cloud, ready, open }) => ({
    name,
    page: `/settings-preview.html?view=accounts&directory=listed&cloud=${cloud}`,
    ready: ready ?? '[data-setting="who-can-unlock"]',
    size: { width: 1280, height: 900 },
    ...(open ? { open } : {}),
    sources: ["src/desktop/account-key/", "src/desktop/cloud/ui/"],
  })),
  {
    name: "settings-mcp-loading",
    page: "/settings-preview.html",
    ready:
      '[data-mcp-servers="loading"][data-connection="connected"] [data-mcp-skeleton] .desktop-skeleton-bar',
    size: { width: 1440, height: 900 },
    sources: [
      "settings-preview.html",
      "src/desktop/settings/fixture/preview.tsx",
      "src/desktop/settings/ui/integrations-tab.tsx",
      "src/desktop/settings/ui/settings.css",
      "src/desktop/ui/skeleton.",
    ],
  },
  {
    name: "settings-plugins",
    page: "/settings-preview.html?view=plugins",
    ready: '[data-plugin="mcpServer:name:github"]',
    size: { width: 1440, height: 900 },
    sources: [
      "settings-preview.html",
      "src/desktop/settings/fixture/preview.tsx",
      "src/desktop/settings/model/plugins.ts",
      "src/desktop/settings/ui/plugins-tab.tsx",
      "src/desktop/settings/ui/plugins-tab.css",
      "src/desktop/settings/ui/use-mcp-servers.ts",
      "src/desktop/settings/model/mcp-servers.ts",
      "src/desktop/ui/mark-tile.",
    ],
  },
  {
    name: "settings-plugins-workspace",
    page: "/settings-preview.html?view=plugins&workspaces=two",
    ready: '[data-plugin="mcpServer:name:github"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator("[data-plugins-add]").click()
      await page.locator("[data-plugins-add-folder]").waitFor()
    },
    sources: [
      "src/desktop/installed-apps/ui/use-app-folder.ts",
      "src/desktop/settings/model/plugins.ts",
      "src/desktop/settings/ui/plugins-tab.tsx",
      "src/desktop/settings/ui/plugins-tab.css",
    ],
  },
  {
    name: "settings-plugins-page",
    page: "/settings-preview.html?view=plugins",
    ready: '[data-plugin="mcpServer:name:github"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page
        .locator('[data-plugin="mcpServer:name:github"] [data-slot="plugin-tile"]')
        .click()
      await page.locator("[data-plugin-page]").waitFor()
    },
    sources: [
      "src/desktop/settings/ui/plugins-tab.tsx",
      "src/desktop/settings/ui/plugins-tab.css",
      "src/desktop/settings/ui/settings-layout.tsx",
      "src/desktop/ui/mark-tile.",
    ],
  },
  {
    name: "settings-plugins-permissions",
    page: "/settings-preview.html?view=plugins&apps=lab",
    ready: '[data-plugin="app:lab-notes"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page
        .locator('[data-plugin="app:lab-notes"] [data-slot="plugin-tile"]')
        .click()
      await page.locator('[data-app-permission="sessions.change.everywhere"]').waitFor()
    },
    sources: [
      "src/desktop/installed-apps/model/app-permissions.ts",
      "src/desktop/installed-apps/ui/app-permissions.",
      "src/desktop/installed-apps/ui/ask-cards.",
      "src/desktop/installed-apps/ui/use-app-permissions.ts",
      "src/desktop/settings/ui/plugins-tab.",
    ],
  },
  {
    name: "settings-plugins-commands",
    page: "/settings-preview.html?view=plugins&apps=lab",
    ready: '[data-plugin="app:lab-notes"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page
        .locator('[data-plugin="app:lab-notes"] [data-slot="plugin-tile"]')
        .click()
      await page.locator('[data-command-button="note"] [role=switch]').click()
      const ask = async (command, chord) => {
        await page
          .locator(`[data-command-shortcut="${command}"] [data-command-shortcut-action]`)
          .click()
        await page.keyboard.press(chord)
      }
      await ask("note", "ControlOrMeta+Shift+KeyY")
      await ask("compare", "ControlOrMeta+Shift+KeyA")
      await page.locator('[data-command-shortcut="compare"] [role=alert]').waitFor()
    },
    sources: [
      "src/desktop/installed-apps/adapters/command-choices.ts",
      "src/desktop/installed-apps/model/command-choices.ts",
      "src/desktop/installed-apps/ui/app-commands.",
      "src/desktop/installed-apps/ui/use-chat-commands.ts",
      "src/desktop/settings/ui/plugins-tab.tsx",
    ],
  },
  {
    name: "settings-plugins-catalogue",
    page: "/settings-preview.html?view=plugins&apps=none",
    ready: '[data-plugins-section="team"] [data-plugin]',
    size: { width: 1440, height: 900 },
    sources: [
      "src/desktop/installed-apps/model/app-catalogue.ts",
      "src/desktop/installed-apps/ui/use-app-catalogue.ts",
      "src/desktop/installed-apps/adapters/sample-installed-apps.ts",
      "src/desktop/settings/fixture/preview.tsx",
      "src/desktop/settings/model/plugins.ts",
      "src/desktop/settings/ui/plugins-tab.tsx",
      "src/desktop/settings/ui/plugins-tab.css",
      "src/desktop/ui/mark-tile.",
    ],
  },
  {
    name: "settings-plugins-catalogue-page",
    page: "/settings-preview.html?view=plugins&apps=none",
    ready: '[data-plugins-section="nessa"] [data-plugin]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page
        .locator('[data-plugins-section="nessa"] [data-slot="plugin-tile"]')
        .first()
        .click()
      await page.locator("[data-plugin-page] [data-plugin-add]").waitFor()
    },
    sources: [
      "src/desktop/settings/model/plugins.ts",
      "src/desktop/settings/ui/plugins-tab.tsx",
      "src/desktop/settings/ui/plugins-tab.css",
      "src/desktop/ui/mark-tile.",
    ],
  },
  {
    name: "settings-plugins-update-page",
    page: "/settings-preview.html?view=plugins&apps=old",
    ready: '[data-plugin="app:student-workspace"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page
        .locator('[data-plugin="app:student-workspace"] [data-slot="plugin-tile"]')
        .click()
      await page.locator("[data-plugin-page] [data-plugin-update]").waitFor()
    },
    sources: [
      "src/desktop/settings/model/plugins.ts",
      "src/desktop/settings/ui/plugins-tab.tsx",
      "src/desktop/settings/ui/plugins-tab.css",
      "src/desktop/ui/mark-tile.",
    ],
  },
  {
    name: "settings-plugins-setup-sheet",
    page: "/settings-preview.html?view=plugins&apps=none",
    ready: '[data-plugins-section="nessa"] [data-plugin]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page
        .locator('[data-plugins-section="nessa"] [data-slot="plugin-tile"]')
        .first()
        .click()
      await page.locator("[data-plugin-page] [data-plugin-add]").click()
      await page.locator("[data-settings-layers] [data-setup-sheet]").waitFor()
    },
    sources: [
      "src/desktop/installed-apps/ui/installed-apps-context.tsx",
      "src/desktop/installed-apps/ui/ask-cards.",
      "src/desktop/installed-apps/ui/setup-sheet.tsx",
      "src/desktop/installed-apps/ui/setup-sheet.css",
      "src/desktop/settings/ui/settings-layout.tsx",
      "src/desktop/settings/ui/settings.css",
    ],
  },
  {
    name: "settings-plugins-critical-sheet",
    page: "/settings-preview.html?view=plugins&apps=none",
    ready: '[data-plugins-section="team"] [data-plugin]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page
        .locator('[data-plugins-section="team"] [data-slot="plugin-tile"]')
        .first()
        .click()
      await page.locator("[data-plugin-page] [data-plugin-add]").click()
      await page.locator('[data-setup-critical="sessions.change.everywhere"]').waitFor()
    },
    sources: [
      "src/desktop/installed-apps/model/setup-sheet.ts",
      "src/desktop/installed-apps/ui/ask-cards.",
      "src/desktop/installed-apps/ui/setup-sheet.tsx",
      "src/desktop/settings/ui/settings.css",
    ],
  },
  {
    name: "settings-linked-devices",
    page: "/settings-preview.html?view=linked-devices",
    ready: '[data-linked="on"] [data-tunnel-more]',
    size: { width: 1440, height: 900 },
    sources: ["src/desktop/settings/ui/tunnel-group.tsx"],
  },
  {
    name: "settings-linked-devices-introduced",
    page: "/settings-preview.html?view=linked-devices&introduced",
    ready: '[data-linked-action="review"]',
    size: { width: 1440, height: 900 },
    sources: ["src/desktop/settings/ui/linked-devices-tab.tsx"],
  },
  {
    name: "devices-introduced",
    page: "/devices-preview.html",
    ready: "[data-devices-introduced]",
    size: { width: 1280, height: 860 },
    sources: [
      "devices-preview.html",
      "src/desktop/devices/fixture/preview.tsx",
      "src/desktop/devices/ui/introduced-phone-tile.tsx",
      "src/desktop/devices/ui/device-tile.tsx",
      "src/desktop/devices/ui/devices-view.tsx",
    ],
  },
  {
    name: "devices-allow-phone",
    page: "/devices-preview.html",
    ready: "[data-devices-introduced]",
    size: { width: 1280, height: 860 },
    open: async (page) => {
      await page.locator("[data-devices-introduced]").click()
      await page.locator("[data-allow-phone]").waitFor()
    },
    sources: [
      "src/desktop/devices/ui/allow-phone-dialog.tsx",
      "src/desktop/devices/ui/allow-phone-dialog.css",
      "src/desktop/ui/dialog-alert.",
    ],
  },
  {
    name: "devices-allow-phone-failed",
    page: "/devices-preview.html?answer=failed",
    ready: "[data-devices-introduced]",
    size: { width: 1280, height: 860 },
    open: async (page) => {
      await page.locator("[data-devices-introduced]").click()
      await page.locator('[data-allow-phone-action="allow"]').click()
      await page.locator("[data-allow-phone-said]").waitFor()
    },
    sources: [
      "src/desktop/devices/ui/allow-phone-dialog.tsx",
      "src/desktop/devices/ui/allow-phone-dialog.css",
      "src/desktop/ui/dialog-alert.",
    ],
  },
  {
    name: "toast-one",
    page: "/devices-preview.html?ssh=add&toast=one",
    ready: "[data-toast]",
    size: { width: 1280, height: 860 },
    scope: "[data-toasts]",
    sources: TOASTS,
  },
  {
    name: "toast-stack",
    page: "/devices-preview.html?ssh=add&toast=stack",
    ready: "[data-toast]",
    size: { width: 1280, height: 860 },
    scope: "[data-toasts]",
    sources: TOASTS,
  },
  {
    name: "toast-stack-expanded",
    page: "/devices-preview.html?ssh=add&toast=stack",
    ready: "[data-toast]",
    open: async (page) => {
      await page.locator("[data-toasts]").hover()
      await page.locator("[data-toasts][data-expanded]").waitFor()
    },
    size: { width: 1280, height: 860 },
    scope: "[data-toasts]",
    sources: TOASTS,
  },
  {
    name: "toast-action",
    page: "/devices-preview.html?ssh=add&toast=action",
    ready: "[data-toast]",
    size: { width: 1280, height: 860 },
    scope: "[data-toasts]",
    sources: TOASTS,
  },
  {
    name: "devices-ssh-add",
    page: "/devices-preview.html?ssh=add",
    ready: '[data-devices-action="add"]',
    size: { width: 1280, height: 860 },
    open: async (page) => {
      await advancedDevices(page)
      await page.locator('[data-devices-action="add"]').first().click()
      await page.locator('[data-devices-add="ssh"]').click()
      await page.locator("[data-ssh-host]").first().waitFor()
    },
    sources: SSH_HOSTS,
  },
  {
    name: "devices-ssh-host",
    page: "/devices-preview.html?ssh",
    ready: '[data-devices-action="add"]',
    size: { width: 1280, height: 860 },
    open: async (page) => {
      await advancedDevices(page)
      await page.locator("[data-devices-ssh-host]").first().click()
      await page.locator("[data-ssh-host-page]").first().waitFor()
    },
    sources: SSH_HOSTS,
  },
  {
    name: "devices-phone-notice",
    page: "/devices-preview.html?notice",
    ready: "[data-phone-request]",
    size: { width: 1280, height: 860 },
    sources: [
      "src/desktop/devices/ui/phone-request-notices.tsx",
      "src/desktop/devices/ui/phone-request-notices.css",
      "src/desktop/ui/notice-card.css",
      "src/desktop/ui/icons/",
    ],
  },
  {
    name: "settings-linked-devices-tunnel",
    page: "/settings-preview.html?view=linked-devices",
    ready: '[data-linked="on"] [data-tunnel-more]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator(css.tunnelMore).click()
      await page.locator(css.tunnel).waitFor()
    },
    sources: ["src/desktop/settings/ui/tunnel-group.tsx"],
  },
  {
    name: "settings-agents",
    page: "/settings-preview.html?view=agents&claude=outdated",
    ready: '[data-agent-runtime="claude"]',
    size: { width: 1440, height: 900 },
    sources: [
      "src/desktop/settings/ui/agent-runtimes-tab.tsx",
      "src/desktop/settings/ui/agent-runtimes.css",
      "src/desktop/settings/fixture/agent-runtimes-fixture.tsx",
    ],
  },
  {
    name: "settings-agents-loading",
    page: "/settings-preview.html?view=agents&listed=no",
    ready: "[data-agent-runtimes-skeleton]",
    size: { width: 1440, height: 900 },
    sources: ["src/desktop/settings/ui/agent-runtimes-tab.tsx"],
  },
  {
    name: "settings-agents-dialog",
    page: "/settings-preview.html?view=agents&claude=outdated",
    ready: '[data-agent-runtime="claude"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-agent-runtime="claude"]').click()
      await page.locator(".agent-runtime-dialog").waitFor()
    },
    sources: [
      "src/desktop/settings/ui/agent-runtimes-tab.tsx",
      "src/desktop/settings/ui/agent-runtimes.css",
    ],
  },
  {
    name: "settings-agents-catalog",
    page: "/settings-preview.html?view=agents&catalog=off",
    ready: '[data-agent-runtime="quokka"]',
    size: { width: 1440, height: 900 },
    sources: [
      "src/desktop/settings/ui/agent-runtimes-tab.tsx",
      "src/desktop/settings/ui/agent-runtimes-provider.tsx",
      "src/desktop/settings/fixture/agent-runtimes-fixture.tsx",
    ],
  },
  {
    name: "settings-agents-catalog-enabled",
    page: "/settings-preview.html?view=agents&catalog=enabled",
    ready: '[data-agent-runtime="quokka"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-agent-runtime="quokka"]').click()
      await page.locator(".agent-runtime-dialog").waitFor()
    },
    sources: ["src/desktop/settings/ui/agent-runtimes-tab.tsx"],
  },
  {
    name: "settings-agents-turning-off",
    page: "/settings-preview.html?view=agents&catalog=turning-off",
    ready: '[data-agent-runtime="quokka"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-agent-runtime="quokka"]').click()
      await page
        .locator(".agent-runtime-dialog")
        .getByRole("button", { name: /^Turn off Quokka/ })
        .click()
      await page.getByText("Turning off…").waitFor()
    },
    sources: [
      "src/desktop/settings/ui/agent-runtimes-tab.tsx",
      "src/desktop/settings/fixture/agent-runtimes-fixture.tsx",
    ],
  },
  {
    name: "settings-agents-enable",
    page: "/settings-preview.html?view=agents&catalog=off",
    ready: '[data-agent-runtime="quokka"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-agent-runtime="quokka"]').click()
      await page.locator(".agent-runtime-dialog").waitFor()
    },
    sources: ["src/desktop/settings/ui/agent-runtimes-tab.tsx"],
  },
  {
    name: "settings-agents-enable-changed",
    page: "/settings-preview.html?view=agents&catalog=changed",
    ready: '[data-agent-runtime="quokka"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-agent-runtime="quokka"]').click()
      await page
        .locator(".agent-runtime-dialog")
        .getByRole("button", { name: "Enable" })
        .click()
      await page.getByText("Its command changed. Enable it again.").waitFor()
    },
    sources: ["src/desktop/settings/ui/agent-runtimes-tab.tsx"],
  },
  {
    name: "settings-agents-enable-member",
    page: "/settings-preview.html?view=agents&catalog=member",
    ready: '[data-agent-runtime="quokka"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-agent-runtime="quokka"]').click()
      await page
        .locator(".agent-runtime-dialog")
        .getByRole("button", { name: "Enable" })
        .click()
      await page.getByText("Only an admin can enable it.").waitFor()
    },
    sources: ["src/desktop/settings/ui/agent-runtimes-tab.tsx"],
  },
  ...[
    { name: "workspace", label: "Workspace", ready: '[data-setting="workspace-layout"]' },
    { name: "chat", label: "Chat", ready: '[data-setting="reply-style"]' },
    { name: "security", label: "Security", ready: '[data-setting="vault-passphrase"]' },
    {
      name: "security-no-code",
      label: "Security",
      ready: '[data-recovery-code-set="false"]',
    },
    { name: "about", label: "About", ready: '[data-setting="version"]' },
  ].map(({ name, label, ready }) => ({
    name: `settings-${name}`,
    page: `/settings-preview.html${name === "security-no-code" ? `?view=${name}` : ""}`,
    ready: ".settings-nav-item",
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.getByRole("tab", { name: "General", exact: true }).click()
      await page
        .locator(".settings-nav-item")
        .and(page.getByRole("button", { name: label, exact: true }))
        .click()
      await page.locator(ready).waitFor()
    },
    sources: [
      `src/desktop/settings/ui/${label.toLowerCase()}-tab.tsx`,
      ...(name === "security" ? ["src/desktop/settings/ui/saved-key-rows.tsx"] : []),
    ],
  })),
  {
    name: "settings-accounts",
    page: "/settings-preview.html?view=accounts",
    ready: '[data-nessa-cloud="sign-in"]',
    size: { width: 1440, height: 900 },
    sources: [
      "src/desktop/settings/ui/accounts-tab.tsx",
      "src/desktop/settings/ui/nessa-cloud-row.tsx",
      "src/desktop/settings/ui/nessa-cloud-row.css",
      "src/desktop/settings/ui/agent37-row.tsx",
      "src/desktop/settings/ui/github-row.tsx",
      "src/desktop/settings/ui/settings-wiring.tsx",
    ],
  },
  {
    name: "settings-accounts-open",
    page: "/settings-preview.html?view=accounts-open",
    ready: '[data-github-state="connected"]',
    size: { width: 1440, height: 1200 },
    sources: [
      "src/desktop/settings/ui/accounts-tab.tsx",
      "src/desktop/settings/ui/github-row.tsx",
      "src/desktop/settings/ui/item-row.css",
      "src/desktop/settings/ui/service-mark.",
      "src/desktop/ui/mark-tile.",
    ],
  },
  {
    name: "settings-accounts-connect-agent37",
    page: "/settings-preview.html?view=accounts-open",
    ready: '[data-agent37-state="disconnected"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-agent37-action="connect"]').click()
      await page.locator("[data-agent37-dialog]").waitFor()
    },
    sources: [
      "src/desktop/settings/ui/agent37-row.tsx",
      "src/desktop/settings/ui/connect-dialog.",
      "src/desktop/settings/ui/service-mark.",
    ],
  },
  {
    name: "settings-accounts-connect-voice-refused",
    page: "/settings-preview.html?view=accounts-open",
    ready: '[data-setting="voice"] button:enabled',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-setting="voice"] button').click()
      await page.locator('[data-voice-key="input"]').fill("sk-refused")
      await page.locator('[data-voice-key="save"]').click()
      await page.locator('[data-voice-key="dialog"]').getByRole("alert").waitFor()
    },
    sources: [
      "src/desktop/settings/ui/voice-key-dialog.tsx",
      "src/desktop/settings/ui/voice-key-row.tsx",
      "src/desktop/settings/ui/connect-dialog.",
      "src/desktop/settings/ui/service-mark.",
    ],
  },
  {
    name: "settings-accounts-clouds",
    page: "/settings-preview.html?view=accounts-clouds",
    ready: '[data-setting="cloud-choice"]',
    size: { width: 1440, height: 1200 },
    sources: [
      "src/desktop/settings/ui/accounts-tab.tsx",
      "src/desktop/clouds/ui/default-cloud-row.tsx",
      "src/desktop/settings/ui/rented-machines-rows.tsx",
    ],
  },
  {
    name: "settings-accounts-connect-away-key",
    page: "/settings-preview.html?view=accounts",
    ready: '[data-away-key="missing"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-away-key-action="add"]').click()
      await page.locator("[data-away-key-dialog]").waitFor()
    },
    sources: ["src/desktop/settings/ui/away-key-rows.tsx"],
  },
  {
    name: "settings-accounts-connect-away-key-narrow",
    page: "/settings-preview.html?view=accounts",
    ready: '[data-away-key="missing"]',
    size: { width: 480, height: 900 },
    open: async (page) => {
      await page.locator('[data-away-key-action="add"]').click()
      await page.locator("[data-away-key-dialog]").waitFor()
    },
    sources: ["src/desktop/settings/ui/away-key-rows.tsx"],
  },
  {
    name: "settings-accounts-connect-lambda",
    page: "/settings-preview.html?view=accounts",
    ready: '[data-setting="lambda"][data-compute-state="disconnected"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page
        .locator('[data-setting="lambda"] [data-compute-action="connect"]')
        .click()
      await page.locator('[data-compute-dialog="lambda"]').waitFor()
    },
    sources: ["src/desktop/settings/ui/rented-machines-rows.tsx"],
  },
  {
    name: "settings-accounts-connect-modal",
    page: "/settings-preview.html?view=accounts",
    ready: '[data-setting="modal"][data-compute-state="disconnected"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-setting="modal"] [data-compute-action="connect"]').click()
      await page.locator('[data-compute-dialog="modal"]').waitFor()
    },
    sources: ["src/desktop/settings/ui/rented-machines-rows.tsx"],
  },
  {
    name: "settings-accounts-connect-modal-narrow",
    page: "/settings-preview.html?view=accounts",
    ready: '[data-setting="modal"][data-compute-state="disconnected"]',
    size: { width: 480, height: 900 },
    open: async (page) => {
      await page.locator('[data-setting="modal"] [data-compute-action="connect"]').click()
      await page.locator('[data-compute-dialog="modal"]').waitFor()
    },
    sources: ["src/desktop/settings/ui/rented-machines-rows.tsx"],
  },
  {
    name: "settings-accounts-stop-machines",
    page: "/settings-preview.html?view=accounts-clouds",
    ready: "[data-compute-group]",
    size: { width: 1440, height: 1200 },
    open: async (page) => {
      await page.locator('[data-compute-action="stop"]').click()
      await page.locator("[data-compute-question]").waitFor()
    },
    sources: ["src/desktop/settings/ui/rented-machines-rows.tsx"],
  },
  {
    name: "settings-gateways",
    page: "/settings-preview.html?view=gateways",
    ready: "[data-gateway-connect]",
    size: { width: 1440, height: 900 },
    sources: ["src/desktop/settings/ui/gateways-tab.tsx"],
  },
  ...[1440, 760].map((width) => ({
    name: `settings-gateways-cloud-boxes-${width}`,
    page: "/settings-preview.html?view=gateways&boxes=some",
    ready: "[data-other-machine]",
    size: { width, height: 900 },
    sources: [
      "src/desktop/settings/ui/cloud-box-rows.tsx",
      "src/desktop/settings/ui/row-actions.tsx",
    ],
  })),
  {
    name: "settings-gateways-delete-box",
    page: "/settings-preview.html?view=gateways&boxes=some",
    ready: "[data-other-machine]",
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-cloud-box="box-Notes"] [data-row-more]').click()
      await page.locator('[data-row-action="delete"]').click()
      await page.locator("[data-row-question]").waitFor()
    },
    sources: ["src/desktop/settings/ui/question.tsx"],
  },
  {
    name: "settings-gateways-dialog",
    page: "/settings-preview.html?view=gateways",
    ready: "[data-gateway-connect]",
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator("[data-gateway-connect]").click()
      await page.locator("[data-gateway-dialog]").waitFor()
    },
    sources: ["src/desktop/settings/ui/gateways-tab.tsx"],
  },
  {
    name: "settings-mcp-dialog",
    page: "/settings-preview.html?view=mcp",
    ready: ".settings-server-add-button",
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator(".settings-server-add-button").click()
      await page.locator(".settings-mcp-dialog").waitFor()
    },
    sources: ["src/desktop/settings/ui/integrations-tab.tsx"],
  },
  {
    name: "settings-privacy",
    page: "/settings-preview.html?view=privacy",
    ready: '[data-section="access"] .settings-button',
    size: { width: 1440, height: 900 },
    sources: [
      "src/desktop/settings/ui/privacy-tab.tsx",
      "src/desktop/settings/ui/permission-rule-rows.tsx",
    ],
  },
  {
    name: "settings-privacy-grants",
    page: "/settings-preview.html?view=privacy",
    ready: '[data-permission="screen-recording"] .settings-button',
    size: { width: 1440, height: 900 },
    sources: [
      "src/desktop/settings/ui/privacy-tab.tsx",
      "src/desktop/permissions/ui/permission-grant-rows.tsx",
      "src/desktop/permissions/ui/permission-grants-context.tsx",
      "src/desktop/permissions/fixture/preview-grants.ts",
    ],
  },
  {
    name: "settings-advanced",
    page: "/settings-preview.html?view=advanced",
    ready: '[data-section="mode"]',
    size: { width: 1440, height: 900 },
    sources: [
      "src/desktop/settings/ui/advanced-tab.tsx",
      "src/desktop/settings/ui/setup-tab.tsx",
      "src/desktop/settings/ui/launch-source-rows.tsx",
    ],
  },
  {
    name: "settings-nessa-cloud-sign-in-elsewhere",
    page: "/settings-preview.html?view=accounts&signIn=elsewhere",
    ready: '[data-nessa-cloud="cancel"]',
    size: { width: 1440, height: 900 },
    sources: ["src/desktop/settings/ui/nessa-cloud-row.tsx"],
  },
  {
    name: "settings-nessa-cloud-sign-in-overtaken",
    page: "/settings-preview.html?view=accounts&signIn=overtaken",
    ready: '[data-nessa-cloud="sign-in"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-nessa-cloud="sign-in"]').click()
      await page.locator('[data-nessa-cloud="continue"]').click()
      await page.locator('[data-nessa-cloud="waiting"]').waitFor()
    },
    sources: ["src/desktop/settings/ui/nessa-cloud-sign-in-dialog.tsx"],
  },
  {
    name: "settings-nessa-cloud-sign-in",
    page: "/settings-preview.html?view=accounts",
    ready: '[data-nessa-cloud="sign-in"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-nessa-cloud="sign-in"]').click()
      await page.locator('[data-nessa-cloud="dialog"]').waitFor()
    },
    sources: [
      "src/desktop/settings/ui/nessa-cloud-sign-in-dialog.tsx",
      "src/desktop/settings/ui/nessa-cloud-row.css",
    ],
  },
  {
    name: "settings-webhooks",
    page: "/settings-preview.html?view=webhooks",
    ready: '[data-webhooks="open-create"]',
    size: { width: 1440, height: 900 },
    sources: [
      "src/desktop/settings/ui/webhooks-tab.tsx",
      "src/desktop/settings/ui/webhooks-tab.css",
      "src/desktop/settings/ui/settings-wiring.tsx",
    ],
  },
  {
    name: "settings-webhooks-empty",
    page: "/settings-preview.html?view=webhooks-empty",
    ready: '[data-webhooks="connect-github"]',
    size: { width: 1440, height: 900 },
    sources: ["src/desktop/settings/ui/webhooks-tab.tsx"],
  },
  {
    name: "settings-webhook-app-menu",
    page: "/settings-preview.html?view=webhooks",
    ready: '[data-webhooks="open-create"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-webhooks="more-hook_preview_app"]').click()
      await page.locator('[data-webhooks="configure-hook_preview_app"]').waitFor()
    },
    sources: ["src/desktop/settings/ui/webhooks-tab.tsx"],
  },
  {
    name: "settings-browser",
    page: "/settings-preview.html?view=browser",
    ready: '[aria-label="Search with: Google"]',
    size: { width: 1440, height: 900 },
    sources: ["src/desktop/settings/ui/browser-settings.tsx"],
  },
  {
    name: "settings-browser-helpers",
    page: "/settings-preview.html?view=browser",
    ready: '[aria-label="Search with: Google"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.addInitScript(() => {
        let callbacks = 0
        window.__TAURI_INTERNALS__ = {
          transformCallback: () => ++callbacks,
          invoke: (command, args) => {
            if (command !== "browser_profile")
              return Promise.reject(new Error(`no host for ${command}`))
            if (args.query.kind === "helpers")
              return Promise.resolve({
                kind: "helpers",
                helpers: [
                  { hosts: ["sso.example.com"], state: "ready" },
                  { hosts: ["login.example.org", "id.example.org"], state: "missing" },
                  { hosts: ["auth.example.net"], state: "failed" },
                ],
              })
            return Promise.resolve({ kind: "kept" })
          },
        }
      })
      const dark = await page.evaluate(() =>
        document.documentElement.classList.contains("dark"),
      )
      await page.reload()
      await page.evaluate(
        (on) => document.documentElement.classList.toggle("dark", on),
        dark,
      )
      await page.locator("[data-cookie-helper]").nth(2).waitFor()
    },
    sources: ["src/desktop/settings/ui/browser-settings.tsx"],
  },
  {
    name: "settings-webhooks-disconnected",
    page: "/settings-preview.html?view=webhooks-disconnected",
    ready: '[data-webhooks="sign-in"]',
    size: { width: 1440, height: 900 },
    sources: [
      "src/desktop/settings/ui/webhooks-tab.tsx",
      "src/desktop/settings/ui/webhooks-tab.css",
    ],
  },
  {
    name: "settings-webhook-create",
    page: "/settings-preview.html?view=webhooks",
    ready: '[data-webhooks="open-create"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-webhooks="open-create"]').click()
      await page.locator('[data-webhooks="create-dialog"]').waitFor()
    },
    sources: [
      "src/desktop/settings/ui/webhook-create-dialog.tsx",
      "src/desktop/settings/ui/webhooks-tab.css",
    ],
  },
  {
    name: "settings-webhook-made",
    page: "/settings-preview.html?view=webhooks",
    ready: '[data-webhooks="open-create"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-webhooks="open-create"]').click()
      await page.locator('[data-webhooks="label-input"]').fill("GitHub PR alerts")
      await page.locator('[data-webhooks="submit-create"]').click()
      await page.locator('[data-webhooks="created-secret"]').waitFor()
    },
    sources: [
      "src/desktop/settings/ui/webhook-create-dialog.tsx",
      "src/desktop/settings/ui/webhooks-tab.css",
    ],
  },
  {
    name: "settings-webhook-secret",
    page: "/settings-preview.html?view=webhooks",
    ready: '[data-webhooks="open-create"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-webhooks="more-hook_preview_stripe"]').click()
      await page.locator('[data-webhooks="secret-hook_preview_stripe"]').click()
      await page.locator('[data-webhooks="secret-input"]').waitFor()
    },
    sources: [
      "src/desktop/settings/ui/webhook-create-dialog.tsx",
      "src/desktop/settings/ui/webhooks-tab.css",
    ],
  },
  {
    name: "settings-plugins-app",
    page: "/settings-preview.html?view=plugins",
    ready: '[data-plugin="app:student-workspace"]',
    size: { width: 1440, height: 900 },
    open: openStudentApp,
    sources: [
      "src/desktop/installed-apps/ui/app-settings.tsx",
      "src/desktop/installed-apps/ui/use-app-changes.ts",
      "src/desktop/installed-apps/model/app-changes.ts",
      "src/desktop/settings/ui/plugins-tab.tsx",
      "src/desktop/settings/ui/plugins-tab.css",
    ],
  },
  {
    name: "settings-plugins-app-unread",
    page: "/settings-preview.html?view=plugins&apps=unread",
    ready: '[data-plugin="app:student-workspace"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page
        .locator('[data-plugin="app:student-workspace"] [data-slot="plugin-tile"]')
        .click()
      await page.locator('[data-app-permissions="unread"]').waitFor()
    },
    sources: [
      "src/desktop/installed-apps/ui/app-settings.tsx",
      "src/desktop/installed-apps/ui/app-permissions.",
      "src/desktop/installed-apps/ui/use-app-permissions.ts",
    ],
  },
  {
    name: "settings-plugins-app-unfinished",
    page: "/settings-preview.html?view=plugins&apps=unfinished",
    ready: '[data-plugin="app:student-workspace"]',
    size: { width: 1440, height: 900 },
    open: openStudentApp,
    sources: [
      "src/desktop/installed-apps/ui/app-settings.tsx",
      "src/desktop/installed-apps/model/setup-sheet.ts",
      "src/desktop/settings/ui/plugins-tab.css",
    ],
  },
  {
    name: "settings-plugins-uninstall",
    page: "/settings-preview.html?view=plugins",
    ready: '[data-plugin="app:student-workspace"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openStudentApp(page)
      await page.locator("[data-installed-app-uninstall]").click()
      await page.locator("[data-uninstall-app]").waitFor()
    },
    sources: ["src/desktop/installed-apps/ui/app-settings.tsx"],
  },
  {
    name: "apps-mounted-app-ready",
    page: "/__lightbox/?state=apps-mounted-app--ready",
    ready: "[data-mounted-app-frame]",
    size: { width: 1280, height: 800 },
    open: async (page) => {
      for (let tries = 0; tries < 100; tries += 1) {
        for (const frame of page.frames()) {
          if (frame === page.mainFrame()) continue
          const shown = await frame
            .evaluate(() => (document.body?.innerText ?? "").trim().length)
            .catch(() => 0)
          if (shown > 0) return
        }
        await page.waitForTimeout(100)
      }
      throw new Error("the mounted app drew nothing")
    },
    sources: ["src/desktop/installed-apps/ui/mounted-app-page.states.tsx"],
  },
  {
    name: "apps-mounted-app-stopped",
    page: "/__lightbox/?state=apps-mounted-app--took-keyboard",
    ready: "[data-mounted-app-frame]",
    size: { width: 1280, height: 800 },
    open: async (page) => {
      const input = page
        .frameLocator("[data-mounted-app-frame]")
        .frameLocator("iframe")
        .locator("input")
      await input.click()
      await page.getByRole("heading").first().click()
      await page.locator('[data-mounted-app-state="took_keyboard"]').waitFor()
    },
    sources: ["src/desktop/installed-apps/ui/mounted-app-page.states.tsx"],
  },
  {
    name: "settings-outside-key",
    page: "/settings-preview.html?view=outside-apps",
    ready: "[data-outside-key-open]:not([disabled])",
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator("[data-outside-key-open]").click()
      await page.locator("[data-outside-key-name]").fill("my-dashboard")
      await page.locator("[data-outside-key-make]").click()
      await page.locator("[data-outside-key-secret]").waitFor()
    },
    sources: [
      "src/desktop/installed-apps/ui/outside-apps.tsx",
      "src/desktop/installed-apps/ui/installed-apps-context.tsx",
      "src/desktop/settings/fixture/preview.tsx",
      "src/desktop/settings/ui/settings.css",
    ],
  },
  {
    name: "settings-accounts-locked-voice",
    page: "/settings-preview.html?view=accounts",
    ready: '[data-setting="voice"] button:not([disabled])',
    size: { width: 1440, height: 900 },
    sources: [
      "src/desktop/settings/ui/voice-key-row.tsx",
      "src/desktop/voice/adapters/voice-gateway.ts",
      "src/desktop/settings/fixture/preview.tsx",
    ],
  },
  {
    name: "settings-webhook-revoke",
    page: "/settings-preview.html?view=webhooks",
    ready: '[data-webhooks="more-hook_preview_github"]',
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator('[data-webhooks="more-hook_preview_github"]').click()
      await page.locator('[data-webhooks="revoke-hook_preview_github"]').click()
      await page.locator('[data-webhooks="revoke-dialog"]').waitFor()
    },
    sources: [
      "src/desktop/settings/ui/webhooks-tab.tsx",
      "src/desktop/settings/ui/webhooks-tab.css",
    ],
  },
  {
    name: "settings-people",
    page: "/settings-preview.html?view=people",
    ready: "[data-people-page]",
    size: { width: 1440, height: 900 },
    sources: [
      "src/desktop/settings/ui/people-tab.tsx",
      "src/desktop/teams/ui/people-page.tsx",
      "src/desktop/teams/ui/teams.css",
      "src/desktop/settings/fixture/preview.tsx",
    ],
  },
  {
    name: "settings-people-alone",
    page: "/settings-preview.html?view=people-alone",
    ready: "[data-people-alone]",
    size: { width: 1440, height: 900 },
    sources: [
      "src/desktop/settings/ui/people-tab.tsx",
      "src/desktop/settings/ui/settings-layout.tsx",
      "src/desktop/settings/ui/settings-controls.tsx",
      "src/desktop/settings/model/belonging.ts",
      "src/desktop/settings/ui/belonging-context.tsx",
      "src/desktop/settings/ui/settings.css",
      "src/desktop/settings/fixture/preview.tsx",
    ],
  },
  {
    name: "settings-people-alone-environments",
    page: "/settings-preview.html?view=environments-people-alone",
    ready: ".settings-environment",
    size: { width: 1440, height: 900 },
    sources: [
      "src/desktop/settings/ui/people-tab.tsx",
      "src/desktop/settings/ui/environment-picker.tsx",
      "src/desktop/settings/ui/settings.css",
      "src/desktop/settings/fixture/preview.tsx",
    ],
  },
  {
    name: "settings-usage-names-gone",
    page: "/settings-preview.html?view=people",
    ready: "[data-people-page]",
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator(".settings-nav-item", { hasText: "Usage & limits" }).click()
      await page.getByText("Deleted team").waitFor()
    },
    sources: [
      "src/desktop/settings/ui/usage-tab.tsx",
      "src/desktop/settings/model/scope-name.ts",
      "src/desktop/settings/fixture/preview.tsx",
    ],
  },
  {
    name: "settings-usage-alone",
    page: "/settings-preview.html?view=people-alone",
    ready: "[data-people-alone]",
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator(".settings-nav-item", { hasText: "Usage & limits" }).click()
      await page.locator("[data-usage-total]").waitFor()
    },
    sources: [
      "src/desktop/settings/ui/usage-tab.tsx",
      "src/desktop/settings/fixture/preview.tsx",
    ],
  },
  {
    name: "settings-people-invited",
    page: "/settings-preview.html?view=people",
    ready: "[data-people-page]",
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.getByText("Invited", { exact: false }).first().click()
      await page.locator("[data-invite-row]").first().waitFor()
    },
    sources: [
      "src/desktop/teams/ui/invites-section.tsx",
      "src/desktop/teams/ui/people-page.tsx",
    ],
  },
  {
    name: "settings-people-rename",
    page: "/settings-preview.html?view=people",
    ready: "[data-people-page]",
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page
        .getByRole("button", { name: /^Actions for / })
        .nth(1)
        .click()
      await page.getByRole("menuitem", { name: "Rename" }).click()
      await page.getByRole("textbox", { name: "Person's name" }).waitFor()
    },
    sources: [
      "src/desktop/teams/ui/people-page.tsx",
      "src/desktop/teams/ui/person-actions.tsx",
    ],
  },
  {
    name: "settings-teams",
    page: "/settings-preview.html?view=people",
    ready: "[data-people-page]",
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator(".settings-nav-item", { hasText: "Teams" }).click()
      await page.locator(".teams-list").waitFor()
    },
    sources: [
      "src/desktop/settings/ui/teams-tab.tsx",
      "src/desktop/teams/ui/teams-list.tsx",
    ],
  },
  {
    name: "settings-organization",
    page: "/settings-preview.html?view=people",
    ready: "[data-people-page]",
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator(".settings-nav-item", { hasText: "Organization" }).click()
      await page.locator("[data-model-keys] [data-model-key]").first().waitFor()
    },
    sources: [
      "src/desktop/settings/ui/organization-tab.tsx",
      "src/desktop/settings/ui/use-team-accounts.tsx",
      "src/desktop/teams/ui/owns-section.tsx",
    ],
  },
  {
    name: "settings-organization-join",
    page: "/settings-preview.html?view=people&enterprise=alone",
    ready: "[data-people-page]",
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator(".settings-nav-item", { hasText: "Organization" }).click()
      await page.getByRole("button", { name: "Join an enterprise…" }).waitFor()
    },
    sources: [
      "src/desktop/settings/ui/organization-tab.tsx",
      "src/desktop/settings/enterprise/ui/admin-sections.tsx",
      "src/desktop/settings/enterprise/fixture/preview-alone.ts",
    ],
  },
  {
    name: "settings-teams-add-people",
    page: "/settings-preview.html?view=people",
    ready: "[data-people-page]",
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator(".settings-nav-item", { hasText: "Teams" }).click()
      await page.getByRole("button", { name: "Engineering" }).click()
      await page.locator('button[aria-label="Add people"]').click()
      await page.locator(".teams-dialog").waitFor()
    },
    sources: [
      "src/desktop/teams/ui/add-people-dialog.tsx",
      "src/desktop/teams/ui/team-page.tsx",
      "src/desktop/settings/ui/teams-tab.tsx",
    ],
  },
  {
    name: "settings-teams-add-people-unmanaged",
    page: "/settings-preview.html?view=people-idp",
    ready: "[data-people-page]",
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator(".settings-nav-item", { hasText: "Teams" }).click()
      await page.getByRole("button", { name: "Engineering" }).click()
      await page.locator('button[aria-label="Add people"]').click()
      await page.locator(".teams-dialog").waitFor()
      await page.locator('input[aria-label="Find someone"]').fill("zzz-no-match")
      await page.locator(".teams-picker-empty").waitFor()
    },
    sources: [
      "src/desktop/teams/ui/add-people-dialog.tsx",
      "src/desktop/teams/ui/team-page.tsx",
      "src/desktop/settings/ui/teams-tab.tsx",
      "src/desktop/teams/ui/teams.css",
    ],
  },
  {
    name: "settings-enterprise-mock",
    page: "/enterprise-mock-preview.html?bare=1&scenario=admin&view=home",
    ready: ".enterprise-page",
    size: { width: 1000, height: 900 },
    sources: [
      "src/desktop/settings/enterprise/mock/ui/enterprise-settings.tsx",
      "src/desktop/settings/enterprise/mock/ui/parts.tsx",
      "src/desktop/settings/enterprise/mock/ui/enterprise-mock.css",
      "src/desktop/settings/enterprise/mock/model/enterprise-mock.ts",
      "src/desktop/settings/enterprise/mock/model/enterprise-fixture.ts",
      "src/desktop/settings/enterprise/mock/fixture/preview.tsx",
      "src/desktop/settings/enterprise/mock/fixture/preview.css",
      "src/desktop/settings/enterprise/mock/enterprise-mock.states.tsx",
      "enterprise-mock-preview.html",
    ],
  },
  {
    name: "settings-enterprise-mock-org",
    page: "/enterprise-mock-preview.html?bare=1&scenario=admin&view=org",
    ready: ".enterprise-page",
    size: { width: 1000, height: 900 },
    sources: [
      "src/desktop/settings/enterprise/mock/ui/enterprise-settings.tsx",
      "src/desktop/settings/enterprise/mock/ui/parts.tsx",
      "src/desktop/settings/enterprise/mock/ui/enterprise-mock.css",
      "src/desktop/settings/enterprise/mock/model/enterprise-mock.ts",
      "src/desktop/settings/enterprise/mock/model/enterprise-fixture.ts",
      "src/desktop/settings/enterprise/mock/fixture/preview.tsx",
      "src/desktop/settings/enterprise/mock/fixture/preview.css",
      "src/desktop/settings/enterprise/mock/enterprise-mock.states.tsx",
      "enterprise-mock-preview.html",
    ],
  },
  {
    name: "settings-enterprise-mock-share",
    page: "/enterprise-mock-preview.html?bare=1&scenario=admin&view=share",
    ready: ".shares-dialog",
    size: { width: 1000, height: 900 },
    sources: [
      "src/desktop/settings/enterprise/mock/ui/share-across.tsx",
      "src/desktop/settings/enterprise/mock/ui/enterprise-mock.css",
      "src/desktop/settings/enterprise/mock/model/enterprise-mock.ts",
      "src/desktop/settings/enterprise/mock/enterprise-mock.states.tsx",
      "src/desktop/settings/enterprise/mock/ui/dialogs.tsx",
    ],
  },
  {
    name: "settings-enterprise-mock-share-paused",
    page: "/enterprise-mock-preview.html?bare=1&scenario=stale&view=share",
    ready: ".shares-dialog",
    size: { width: 1000, height: 900 },
    sources: [
      "src/desktop/settings/enterprise/mock/ui/share-across.tsx",
      "src/desktop/settings/enterprise/mock/ui/enterprise-mock.css",
      "src/desktop/settings/enterprise/mock/model/enterprise-mock.ts",
      "src/desktop/settings/enterprise/mock/enterprise-mock.states.tsx",
    ],
  },
  ...sharingScreens.map(([name, cloud, ready, ...steps]) => ({
    name: `sharing-${name}`,
    page: `/desktop.html?cloud=${cloud}`,
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      for (const step of steps) await page.locator(step).first().click()
      await page.locator(ready).first().waitFor()
      await page.waitForTimeout(600)
    },
    sources: sharingSources,
  })),
  ...[
    ["builders", "?cloud=build-builders&view=builders", ".publish-row"],
    ["draft", "?cloud=build-draft&view=draft", ".building-strip"],
    ["two-changes", "?cloud=build-merge"],
    ["two-changes-merged", "?cloud=build-merged"],
    ["copy", "?cloud=publish-live&view=copy"],
  ].map(([name, query, ready = '[role="dialog"]']) => ({
    name: `building-${name}`,
    page: `/building-preview.html${query}`,
    ready,
    size: { width: 760, height: 480 },
    sources: ["building-preview.html", "src/desktop/publish/ui/"],
  })),
  githubIssues("list"),
  githubIssues("opened", openGithubIssue),
  githubIssues("diagram", async (page) => {
    await openGithubIssue(page)
    await page
      .getByRole("button", { name: /expand/i })
      .first()
      .click()
    await page.locator("dialog[open]").waitFor()
  }),
  {
    name: "shared-with-you",
    page: `${sharesPreview.page}?view=list`,
    ready: sharesPreview.ready,
    size: { width: 1200, height: 800 },
    sources: [
      "shares-preview.html",
      `${SHARES}fixture/preview.tsx`,
      `${SHARES}ui/shared-with-you.tsx`,
      `${SHARES}ui/shared-with-you-row.tsx`,
      `${SHARES}ui/shares.css`,
    ],
  },
  {
    name: "shared-project-chats",
    page: `${sharesPreview.page}?view=project`,
    ready: sharesPreview.ready,
    size: { width: 1200, height: 800 },
    sources: sharedProjectSources,
  },
  {
    name: "shared-project-chats-unlisted-lead",
    page: `${sharesPreview.page}?view=project&lead=unlisted`,
    ready: sharesPreview.ready,
    size: { width: 1200, height: 800 },
    sources: sharedProjectSources,
  },
  {
    name: "shared-project-chats-failed",
    page: `${sharesPreview.page}?view=project&chats=failed`,
    ready: sharesPreview.ready,
    size: { width: 1200, height: 800 },
    sources: sharedProjectSources,
  },
  {
    name: "issue-provider-picker",
    page: "/issue-provider-preview.html?view=picker",
    ready: '[data-issue-source="nessa"]',
    size: { width: 760, height: 580 },
    open: async (page) => {
      await page.locator("[data-channel-issues] button").first().click()
      await page.locator('[data-value="provider"]').waitFor()
    },
    sources: [
      "issue-provider-preview.html",
      "src/desktop/issues/fixture/preview.tsx",
      "src/desktop/issues/ui/issue-source.tsx",
    ],
  },
  {
    name: "issue-provider-slot",
    page: "/issue-provider-preview.html?view=slot",
    ready: ".issue-detail-title",
    size: { width: 960, height: 720 },
    open: async (page) => {
      const frame = page.locator(".issue-provider-slot iframe")
      await frame.waitFor()
      await page
        .frameLocator(".issue-provider-slot iframe")
        .frameLocator("iframe")
        .locator('body[data-slot-state="shown"]')
        .waitFor()
    },
    sources: [
      "src/desktop/issues/fixture/preview.tsx",
      "src/desktop/issues/fixture/slot-page.ts",
      "src/desktop/issues/ui/provider-slot.tsx",
      "src/desktop/issues/ui/issues.css",
    ],
  },
  {
    name: "issue-provider-structured",
    page: "/issue-provider-preview.html?view=structured",
    ready: ".issue-provider-row",
    size: { width: 960, height: 720 },
    open: async (page) => {
      const row = page.locator(".issue-provider-row")
      const search = page.getByLabel("Search tasks")
      await search.fill("projectStatus")
      await row.waitFor({ state: "detached" })
      await search.fill("Review Documentation")
      await row.waitFor()
      if ((await row.count()) !== 1 || (await row.innerText()).includes("projectStatus"))
        throw new Error("Expected one provider task without serialized metadata")
      await row.click()
      const info = page.locator(".issue-provider-info")
      await info.waitFor()
      if ((await info.locator("div").first().innerText()) !== "Review · Documentation")
        throw new Error("Expected status and label in the task dialog")
    },
    sources: [
      "src/desktop/issues/model/issue-list.ts",
      "src/desktop/issues/ui/provider-cards.tsx",
    ],
  },
  {
    name: "issue-provider-detail",
    page: "/issue-provider-preview.html?view=detail",
    ready: ".issue-provider-row",
    size: { width: 960, height: 720 },
    open: async (page) => {
      await page.locator(".issue-provider-row").first().click()
      await page
        .getByRole("dialog", { name: "Verify the publishing checklist" })
        .waitFor()
      await page
        .locator(".issue-provider-discussion .issue-comment-text code")
        .first()
        .waitFor()
    },
    sources: [
      "src/desktop/issues/ui/provider-cards.tsx",
      "src/desktop/issues/ui/issue-texts.tsx",
    ],
  },
  {
    name: "issue-provider-discussion-empty",
    page: "/issue-provider-preview.html?view=quiet",
    ready: ".issue-provider-row",
    size: { width: 960, height: 720 },
    open: async (page) => {
      await page.locator(".issue-provider-row").first().click()
      await page
        .locator(".issue-provider-discussion > .issue-comment-text strong")
        .first()
        .waitFor()
    },
    sources: ["src/desktop/issues/ui/provider-cards.tsx"],
  },
  {
    name: "issue-provider-discussion-unavailable",
    page: "/issue-provider-preview.html?view=unavailable",
    ready: ".issue-provider-row",
    size: { width: 960, height: 720 },
    open: async (page) => {
      await page.locator(".issue-provider-row").first().click()
      await page.locator(".issue-provider-discussion button").first().waitFor()
    },
    sources: ["src/desktop/issues/ui/provider-cards.tsx"],
  },
  {
    name: "issue-provider-wrapped",
    page: "/issue-provider-preview.html?view=wrapped",
    ready: ".issue-provider-row",
    size: { width: 390, height: 720 },
    open: async (page) => {
      await openProviderReview(page)
      await page.getByRole("button", { name: "Revision: Revision 2" }).click()
      await page.getByRole("menuitemradio", { name: "Revision 1" }).click()
      await page.locator('[data-slot="change-diff-view"]').waitFor()
      await page.getByText("Ready for publication", { exact: false }).first().waitFor()
      for (const slot of ["focus-view-close", "focus-view-body", "changes-view-main"]) {
        const box = await page.locator('[data-slot="' + slot + '"]').boundingBox()
        if (!box || box.x < 0 || box.x + box.width > 390)
          throw new Error(slot + " outside the viewport")
      }
    },
    sources: ["src/desktop/issues/ui/provider-cards.tsx"],
  },
  {
    name: "issue-provider-reviews-unavailable",
    page: "/issue-provider-preview.html?view=unavailable",
    ready: ".issue-provider-row",
    size: { width: 1440, height: 840 },
    open: async (page) => {
      for (const mode of ["list", "board"]) {
        if (mode === "board")
          await page.getByText("Board", { exact: true }).first().click()
        const card = page
          .locator(
            `[data-showing=${mode}] ${mode === "board" ? ".issue-card" : ".issue-provider-row"}`,
          )
          .first()
        await card.click()
        await page.getByText("View reviews", { exact: true }).click()
        await page.getByText("No review details available.", { exact: true }).waitFor()
        await page.getByText("Reload to see your tasks", { exact: true }).waitFor()
        await page.getByText("Reload tasks", { exact: true }).click()
        await card.waitFor()
      }
      await page.locator(".issue-card").first().click()
      await page.getByText("View reviews", { exact: true }).click()
      await page.getByText("No review details available.", { exact: true }).waitFor()
    },
    sources: ["src/desktop/issues/ui/issues-view.tsx"],
  },
  {
    name: "issue-provider-reviews",
    page: "/issue-provider-preview.html?view=detail",
    ready: ".issue-provider-row",
    size: { width: 960, height: 720 },
    open: async (page) => {
      await openProviderReview(page)
      await page.getByText("Publish the release notes", { exact: true }).waitFor()
      await page.keyboard.press("Escape")
      await page.locator(".issue-provider-row").first().click()
      await page.getByText("View reviews", { exact: true }).waitFor()
      if (await page.getByText("Publish the release notes", { exact: true }).count())
        throw new Error("Review data survived dismissal")
      await page.getByText("View reviews", { exact: true }).click()
      await page.getByText("Publish the release notes", { exact: true }).waitFor()
      const revision = page.getByRole("button", { name: /^Revision:/ })
      await page.getByText("Checkout required for diff").waitFor()
      await page
        .getByText("Repository 3/docs/release/publishing-checklist.md", { exact: true })
        .waitFor()
      if (
        await page
          .locator(
            '[data-slot="focus-view-sidebar-toggle"],[data-slot="changes-view-toolbar"]',
          )
          .count()
      )
        throw new Error("Unavailable diffs reported empty review progress")
      await revision.click()
      await page.getByRole("menuitemradio", { name: "Revision 1" }).click()
      await page
        .locator(
          '[data-changes-view][data-changes-mode="diff"] [data-slot="changes-view-toolbar"]',
        )
        .waitFor()
      await page.locator('[data-slot="focus-view-sidebar-toggle"]').waitFor()
      await page
        .locator(".issue-provider-thread pre code")
        .getByText("echo sample")
        .waitFor()
      if (await page.locator(".issue-provider-thread :is(a,img,button)").count())
        throw new Error("Provider Markdown created an active element")
      const patch = page.locator('[data-slot="diff-file"]')
      await patch.getByText("Final release", { exact: false }).first().waitFor()
      if ((await patch.count()) !== 3) throw new Error("Expected three patches")
      const tree = await page
        .locator('[data-sidebar="shown"] [data-slot="focus-view-sidebar"]')
        .boundingBox()
      const diff = await patch.first().boundingBox()
      if (!tree || !tree.width || !diff || tree.x + tree.width > diff.x)
        throw new Error("Expected changed files to the left of the diff")
      for (const prefix of [
        "File 1/Snapshot 1/",
        "File 2/Repository 2/",
        "File 3/Repository 2/",
      ]) {
        await page
          .locator('[data-slot="diff-file"][data-path^="' + prefix + '"]')
          .waitFor()
      }
      await page.getByText("Split", { exact: true }).click()
      await patch.locator('[data-diff-type="split"]').first().waitFor()
      await page.getByText("Unified", { exact: true }).click()
      await page
        .locator(".issue-provider-thread strong")
        .getByText("release date")
        .waitFor()
      await page
        .locator(".issue-provider-thread code")
        .getByText("CHANGELOG.md")
        .waitFor()
      await patch.getByText("Ready for publication", { exact: false }).first().waitFor()
      await page.locator('[data-slot="diff-file-reviewed"]').first().click()
      await page
        .locator('[data-slot="changes-view-progress"]')
        .filter({ hasText: "1/3" })
        .waitFor()
      await revision.click()
      await page.getByRole("menuitemradio", { name: "Revision 2" }).click()
      await page.getByText("Checkout required for diff").waitFor()
      if ((await patch.count()) || (await page.locator(".issue-provider-thread").count()))
        throw new Error("Previous revision survived")
      await revision.click()
      await page.getByRole("menuitemradio", { name: "Revision 1" }).click()
      await page
        .locator('[data-slot="changes-view-progress"]')
        .filter({ hasText: "0/3" })
        .waitFor()
    },
    sources: [
      "src/desktop/ui/change-review.tsx",
      "src/desktop/issues/ui/provider-cards.tsx",
    ],
  },
  {
    name: "issue-provider-mirrored",
    page: "/issue-provider-preview.html?view=mirrored",
    ready: ".issues-list-row",
    size: { width: 1440, height: 840 },
    open: async (page) => {
      const rows = page.locator("[data-showing=list] .issues-list-row")
      await rows.nth(1).waitFor()
      if ((await rows.count()) !== 2) throw new Error("a saved provider task shows once")
      await page.getByText("Board", { exact: true }).first().click()
      await page.locator(".issue-card").nth(1).waitFor()
    },
    sources: [
      "src/desktop/issues/ui/issues-view.tsx",
      "src/desktop/issues/model/issue-copy.ts",
    ],
  },
  {
    name: "issue-provider-search",
    page: "/issue-provider-preview.html?view=search",
    ready: ".issue-provider-row",
    size: { width: 960, height: 720 },
    open: async (page) => {
      await page.getByLabel("Search tasks").fill("publishing")
      await page.getByText("No matches in loaded tasks", { exact: true }).waitFor()
      await page.getByText("Load next page", { exact: true }).click()
      await page.getByText("Verify the publishing checklist", { exact: true }).waitFor()
    },
    sources: ["src/desktop/issues/ui/issues-view.tsx"],
  },
  {
    name: "issue-provider-empty-page",
    page: "/issue-provider-preview.html?view=empty",
    ready: ".issues-view[data-phase=live]",
    size: { width: 960, height: 720 },
    open: async (page) => {
      await page.getByText("Load next page", { exact: true }).waitFor()
      if (await page.locator(".issues-tab .issues-count").count())
        throw new Error("A partial page cannot give totals")
      if (await page.getByText("No tasks yet", { exact: true }).count())
        throw new Error("A partial page cannot establish an empty project")
    },
    sources: ["src/desktop/issues/ui/issues-view.tsx"],
  },
  {
    name: "shared-project-tasks",
    page: `${sharesPreview.page}?view=project`,
    ready: sharesPreview.ready,
    size: { width: 1200, height: 800 },
    open: async (page) => {
      await page.locator(sharesPreview.tasks).click()
      await page.locator(sharesPreview.taskRow).first().waitFor()
    },
    sources: [
      ...sharedProjectSources,
      "src/desktop/issues/ui/issues-view.tsx",
      "src/desktop/issues/ui/issues-parts.tsx",
      "src/desktop/issues/ui/issues-list.",
      "src/desktop/issues/ui/issues-context.tsx",
      "src/desktop/issues/ui/issues.css",
    ],
  },
  {
    name: "workspace-owner-note",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.getByText("Frosted sidebar loses blur mid-slide").first().click()
      await page.locator("[data-note]").first().waitFor()
      await page.mouse.move(1400, 880)
    },
    sources: [
      "src/conversation/ui/transcript-note.tsx",
      "src/desktop/workspace/ui/transcript/message.tsx",
    ],
  },
  {
    name: "shared-project-board",
    page: `${sharesPreview.page}?view=project`,
    ready: sharesPreview.ready,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator(sharesPreview.tasks).click()
      await page.locator(sharesPreview.taskRow).first().waitFor()
      await page
        .getByRole("button", { name: "Board", exact: true })
        .or(page.getByRole("radio", { name: "Board" }))
        .first()
        .click()
      await page.locator(".issue-card").first().waitFor()
    },
    sources: ["src/desktop/issues/ui/issues-board.tsx"],
  },
  {
    name: "shared-with-you-reached",
    page: `${sharesPreview.page}?view=list&reached=1&away=1`,
    ready: sharesPreview.ready,
    size: { width: 1200, height: 800 },
    sources: [
      `${SHARES}ui/shared-with-you.tsx`,
      `${SHARES}model/reached.ts`,
      `${SHARES}ui/shares-context.tsx`,
    ],
  },
  {
    name: "shared-project-reached",
    page: `${sharesPreview.page}?view=reached&reached=1`,
    ready: sharesPreview.ready,
    size: { width: 1200, height: 800 },
    sources: [`${SHARES}ui/shared-project.tsx`, `${SHARES}ui/shared-access.tsx`],
  },
  {
    name: "shared-project-reached-away",
    page: `${sharesPreview.page}?view=reached&reached=1&away=1`,
    ready: sharesPreview.ready,
    size: { width: 1200, height: 800 },
    sources: [
      `${SHARES}ui/shared-project.tsx`,
      `${SHARES}ui/shared-access.tsx`,
      `${SHARES}ui/shares.css`,
    ],
  },
  {
    name: "shared-project-reached-tasks",
    page: `${sharesPreview.page}?view=reached&reached=1`,
    ready: sharesPreview.ready,
    size: { width: 1200, height: 800 },
    open: async (page) => {
      await page.locator(sharesPreview.tasks).click()
      await page.locator(sharesPreview.taskRow).first().waitFor()
    },
    sources: [
      `${SHARES}ui/shared-project.tsx`,
      "src/desktop/issues/ui/issues-view.tsx",
      "src/desktop/issues/ui/issues-parts.tsx",
      "src/desktop/issues/ui/issues-list.tsx",
    ],
  },
  {
    name: "shared-issue-reached-away",
    page: `${sharesPreview.page}?view=issue&reached=1&away=1`,
    ready: "[data-shared-issue] .issue-detail",
    size: { width: 1200, height: 800 },
    sources: [
      `${SHARES}ui/shared-issue.tsx`,
      `${SHARES}ui/shared-access.tsx`,
      "src/desktop/ui/quiet-note.tsx",
      "src/desktop/ui/quiet-note.css",
      "src/desktop/issues/ui/issue-detail.tsx",
      "src/desktop/issues/ui/issue-card.tsx",
      "src/desktop/issues/ui/sections/question-entry.tsx",
      "src/desktop/issues/ui/threads.ts",
      "src/desktop/issues/ui/issue-page.tsx",
    ],
  },
  {
    name: "project-new-tab",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: openProjectNewTab,
    sources: [
      "src/desktop/issues/ui/new-tab.",
      "src/desktop/issues/ui/project-page.",
      "src/desktop/issues/ui/tab-keys.ts",
    ],
  },
  {
    name: "project-app-page",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openProjectNewTab(page)
      await page
        .locator(".project-new-tab-tile", { hasText: "Student workspace" })
        .click()
      await page
        .locator("[data-app-view]:not([hidden]) [data-mounted-app-frame]")
        .waitFor()
      await page.waitForTimeout(400)
    },
    sources: [
      "src/desktop/issues/ui/app-homes.",
      "src/desktop/issues/ui/new-tab.",
      "src/desktop/issues/ui/project-page.",
    ],
  },
  {
    name: "project-new-chat-header",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openProjectNewTab(page)
      await page.getByRole("button", { name: "New chat", exact: true }).last().click()
      await page.locator(css.homeCustomize).hover()
      await page.waitForTimeout(400)
    },
    sources: [
      "src/desktop/styles.css",
      "src/desktop/ui/header-",
      "src/desktop/split-panes/adapters/dom/flip.tsx",
      "src/desktop/split-panes/ui/split-panes.css",
    ],
  },
  {
    name: "project-new-tab-suggestions",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openProjectNewTab(page)
      await page.locator(".project-new-tab-field input").fill("example.com")
      await page.locator(".project-new-tab-row").first().waitFor()
    },
    sources: ["src/desktop/issues/ui/new-tab."],
  },
  {
    name: "library-grid",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: openLibrary,
    sources: librarySources,
  },
  libraryActions("folders", async () => {}),
  libraryActions("card-menu", async (page) => {
    await page.locator("[data-library-card]").first().click({ button: "right" })
    await page.getByRole("menuitem").first().waitFor()
  }),
  libraryActions("page-menu", async (page) => {
    await page.locator(".library-title").click({ button: "right" })
    await page.getByRole("menuitem").first().waitFor()
  }),
  libraryActions("copy-box", async (page) => {
    await page.locator("[data-library-add]").click()
    await page.getByRole("menuitem", { name: "Copy from a link…" }).click()
    await page.getByRole("textbox", { name: "Link to the app" }).waitFor()
  }),
  libraryActions("naming", async (page) => {
    await page.locator(FOLDER).first().focus()
    await page.keyboard.press("F2")
    await page.locator('[data-slot="folder-tile-field"]').waitFor()
  }),
  libraryActions("naming-refused", async (page) => {
    await page.locator(FOLDER).first().focus()
    await page.keyboard.press("F2")
    await page.locator('[data-slot="folder-tile-field"]').fill("a/b")
    await page.keyboard.press("Enter")
    await page.getByText("Couldn’t use that name").waitFor()
  }),
  libraryActions("rename", async (page) => {
    await page.locator("[data-library-card]").first().click({ button: "right" })
    await page.getByRole("menuitem", { name: "Rename", exact: true }).click()
    await page.getByRole("textbox", { name: "Name" }).fill("a/b")
    await page.getByRole("alert").waitFor()
  }),
  libraryActions("where-menu", async (page) => {
    await page.locator('[data-library-filter="where"]').click()
    await page.getByRole("menuitemradio").first().waitFor()
  }),
  libraryActions("list", async (page) => {
    await page.getByRole("radio", { name: "List" }).click()
    await page.locator("[data-library-results='list']").waitFor()
  }),
  libraryActions("in-folder", async (page) => {
    await page.locator(FOLDER).first().click()
    await page.locator(".library-crumb-back").waitFor()
  }),
  libraryActions("phone-list", async (page) => {
    await page.getByRole("radio", { name: "List" }).click()
    await page.setViewportSize({ width: 390, height: 844 })
    await page.locator("[data-library-results='list']").waitFor()
  }),
  {
    ...libraryActions("folders-over-a-list", async (page) => {
      await page.getByRole("radio", { name: "List" }).click()
      await page.locator("[data-library-results='list']").waitFor()
    }),
    check: (page) =>
      page.evaluate(() => {
        const middle = (selector) => {
          const box = document.querySelector(selector).getBoundingClientRect()
          return (box.left + box.right) / 2
        }
        const [folder, file] = [".glass-folder", ".library-row-icon"].map(middle)
        return Math.abs(folder - file) <= 0.5
          ? []
          : [`the folder's middle is at ${folder} px and the file icons' at ${file} px`]
      }),
  },
  {
    name: "library-type-menu",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openLibrary(page)
      await page.locator('[data-library-filter="type"]').click()
      await page.getByRole("menuitemradio").first().waitFor()
    },
    sources: librarySources,
  },
  {
    name: "library-app-menu",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openLibrary(page)
      await page.locator('[data-library-filter="app"]').click()
      await page.getByRole("menuitemradio").first().waitFor()
    },
    sources: librarySources,
  },
  {
    name: "library-list",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openLibrary(page)
      await page.getByRole("radio", { name: "List" }).click()
      await page.locator("[data-library-results='list']").waitFor()
    },
    sources: librarySources,
  },
  {
    name: "library-projects",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openLibrary(page)
      await page.getByRole("tab", { name: "Projects" }).click()
      await page.locator("[data-library-folder]").first().waitFor()
    },
    sources: librarySources,
  },
  {
    name: "issues-library",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: openIssuesLibrary,
    sources: [
      ...librarySources,
      "src/desktop/issues/ui/project-page.",
      "src/desktop/issues/ui/issues-sidebar.tsx",
      "src/desktop/issues/ui/issue-glyphs.tsx",
    ],
  },
  {
    name: "library-artifact-tab",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: openLibraryTab,
    sources: libraryTabSources,
  },
  {
    name: "library-artifact-tab-chat",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openLibraryTab(page)
      await page.getByRole("button", { name: "Show chat" }).click()
      await page.locator(".artifact-tab-chat").waitFor()
    },
    sources: libraryTabSources,
  },
  {
    name: "library-new-tab",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openIssuesLibrary(page)
      await page.keyboard.press("ControlOrMeta+KeyT")
      await page.locator(".library-new-tab").waitFor()
    },
    sources: libraryTabSources,
  },
  {
    name: "project-artifacts",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openProjectNewTab(page)
      await page.locator(".project-new-tab-tile", { hasText: "Artifacts" }).click()
      await page.locator("[data-project-artifacts] [data-library-card]").first().waitFor()
    },
    sources: librarySources,
  },
  {
    name: "project-browser-tab",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: openProjectBrowser,
    sources: [
      "src/desktop/browser/browser-surface.tsx",
      "src/desktop/browser/browser-view.css",
      "src/desktop/browser/browser-view.tsx",
      "src/desktop/browser/sample-browser.tsx",
    ],
  },
  {
    name: "project-browser-address",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openProjectBrowser(page)
      await page.locator('.project-browser button[aria-label="Web address"]').click()
      await page.locator('.browser-address-surface [role="option"]').first().waitFor()
      await page
        .locator(".browser-address-rows[data-browser-held]")
        .waitFor({ state: "detached" })
    },
    sources: ["src/desktop/browser/address-bar."],
  },
  {
    name: "link-preview-project",
    page: "/__lightbox/?state=window-link-pop-up--project-view",
    ready: "[data-link-preview]",
    size: { width: 1280, height: 800 },
    sources: [
      "src/desktop/workspace/ui/link-preview/",
      "src/desktop/issues/adapters/store/link-landing.ts",
    ],
  },
  {
    name: "link-preview-panel",
    page: "/__lightbox/?state=window-link-pop-up--three-panes",
    ready: "[data-link-preview]",
    size: { width: 1280, height: 800 },
    sources: [
      "src/desktop/workspace/ui/link-preview/",
      "src/desktop/workspace/adapters/store/link-commands.ts",
    ],
  },
  {
    name: "browser-site-window-sign-in",
    page: "/__lightbox/?state=browser-site-window--sign-in",
    ready: "[data-popup-window]",
    size: { width: 1280, height: 800 },
    sources: ["src/desktop/browser/popup-window", "src/desktop/browser/page-cover-image"],
  },
  {
    name: "browser-site-window-long-address",
    page: "/__lightbox/?state=browser-site-window--long-address",
    ready: "[data-popup-window]",
    size: { width: 1280, height: 800 },
    sources: ["src/desktop/browser/popup-window", "src/desktop/browser/page-cover-image"],
  },
  {
    name: "browser-swipe-back",
    page: "/__lightbox/?state=browser-swipe-between-pages--back",
    ready: '[data-page-swipe="pull"]',
    size: { width: 1440, height: 900 },
    open: (page) => page.waitForTimeout(2_400),
    sources: ["src/desktop/browser/page-swipe"],
  },
  {
    name: "browser-swipe-pages-before",
    page: "/__lightbox/?state=browser-swipe-between-pages--pages-before",
    ready: '[data-page-swipe="list"]',
    size: { width: 1440, height: 900 },
    open: (page) => page.waitForTimeout(2_400),
    sources: ["src/desktop/browser/page-swipe"],
  },
  {
    name: "browser-swipe-pages-after",
    page: "/__lightbox/?state=browser-swipe-between-pages--pages-after",
    ready: '[data-page-swipe="list"]',
    size: { width: 1440, height: 900 },
    open: (page) => page.waitForTimeout(2_400),
    sources: ["src/desktop/browser/page-swipe"],
  },
  {
    name: "project-browser-split",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openProjectBrowser(page)
      await dragBrowserBeside(page)
    },
    sources: [
      "src/desktop/browser/page-slot.tsx",
      "src/desktop/workspace/ui/panes/browser-pane.tsx",
      "src/desktop/workspace/ui/panes/pane-grid.tsx",
      "src/desktop/workspace/ui/panes/panes.css",
      "src/desktop/issues/ui/project-page.",
    ],
  },
  {
    name: "project-tab-card",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openProjectBrowser(page)
      await page.locator('.project-tabs [role="tab"]').first().click()
      await page.locator('.project-tabs [role="tab"][data-tab^="web:"]').hover()
      await page.locator(".project-tab-card").waitFor()
    },
    sources: ["src/desktop/issues/ui/browser-tab-card.tsx"],
  },
  {
    name: "project-tab-panes-menu",
    scope: ".project-tab-panes",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openProjectBrowser(page)
      await dragBrowserBeside(page)
      await page.locator(".issues-add:visible").first().click()
      await page.locator("button.project-tab-icon").first().click()
      await page.locator(".project-tab-panes").waitFor()
    },
    sources: ["src/desktop/issues/ui/tab-panes-menu.tsx"],
  },
  {
    name: "browser-bookmark-card",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openProjectBrowser(page)
      await page.getByRole("button", { name: /^Bookmark this page/ }).click()
      await page.getByRole("dialog", { name: "Bookmark added" }).waitFor()
    },
    sources: [
      "src/desktop/browser/bookmark",
      "src/desktop/browser/browser-view.css",
      "src/desktop/ui/pointed-card",
    ],
  },
  {
    name: "browser-bookmarks-menu",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openProjectBrowser(page)
      await page.getByRole("button", { name: /^Bookmark this page/ }).click()
      await page.getByRole("dialog", { name: "Bookmark added" }).waitFor()
      await page.keyboard.press("Enter")
      const bar = page.locator(".project-browser .workspace-browser-toolbar")
      await bar.getByRole("button", { name: "More", exact: true }).click()
      await page.getByRole("menuitem", { name: "Bookmarks", exact: true }).hover()
      await page.locator(".workspace-browser-bookmarks").waitFor()
    },
    sources: [
      "src/desktop/browser/bookmark-menu.tsx",
      "src/desktop/browser/browser-menu.tsx",
    ],
  },
  {
    name: "browser-page-row-card",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openProjectBrowser(page)
      await page.locator(".issues-side .issues-side-new").click()
      await page.locator(".project-new-tab-field input").fill("example.com")
      await page.keyboard.press("Enter")
      await page.locator(".issues-side [data-space]").first().hover()
      await page.locator(".page-row-card").waitFor()
    },
    sources: [
      "src/desktop/issues/ui/page-row-card.tsx",
      "src/desktop/issues/ui/general-tabs.tsx",
    ],
  },
  {
    name: "project-browser-split-narrow",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 800 },
    open: async (page) => {
      await openProjectBrowser(page)
      await dragBrowserBeside(page)
      await page.setViewportSize({ width: 800, height: 800 })
      const bar = page.locator(".workspace-browser-pane .workspace-browser-toolbar")
      const add = page.locator(".workspace-titlebar-extra .issues-add")
      await bar.getByRole("button", { name: "Close Pane" }).hover()
      const [close, corner] = await Promise.all([
        bar.getByRole("button", { name: "Close Pane" }).boundingBox(),
        add.boundingBox(),
      ])
      if (close.x + close.width > corner.x)
        throw new Error("the split bar's controls run under Add")
    },
    sources: [
      "src/desktop/browser/browser-view.css",
      "src/desktop/issues/ui/project-page.css",
    ],
  },
  {
    name: "project-browser-private-narrow",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 800 },
    open: async (page) => {
      await openProjectBrowser(page)
      await page.getByRole("button", { name: "Private browsing" }).click()
      await page.locator(".project-tab[data-private]").waitFor()
      await page.setViewportSize({ width: 760, height: 800 })
      await page
        .locator(".project-browser:not([hidden])")
        .getByRole("button", { name: "Leave private browsing" })
        .waitFor()
    },
    sources: ["src/desktop/browser/browser-view.css"],
  },
  {
    name: "project-browser-downloads",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openProjectBrowser(page)
      await page.getByRole("button", { name: "Downloads" }).click()
      await page
        .getByRole("dialog", { name: "Downloads" })
        .getByText("installer.dmg")
        .waitFor()
    },
    sources: [
      "src/desktop/browser/browser-downloads.tsx",
      "src/desktop/browser/browser-surface.tsx",
      "src/desktop/browser/browser-view.css",
    ],
  },
  {
    name: "project-browser-menu",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openProjectBrowser(page)
      await page.getByRole("button", { name: "More" }).click()
      await page.locator("[data-browser-menu]").waitFor()
    },
    sources: [
      "src/desktop/browser/browser-menu.tsx",
      "src/desktop/browser/browser-view.css",
    ],
  },
  {
    name: "project-browser-clear",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openProjectBrowser(page)
      await page.getByRole("button", { name: "More" }).click()
      await page.getByRole("menuitem", { name: "Clear browsing data…" }).click()
      await page.getByRole("dialog", { name: "Clear browsing data" }).waitFor()
    },
    sources: ["src/desktop/browser/clear-browsing.tsx"],
  },
  {
    name: "project-browser-history",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openProjectBrowser(page)
      await page.getByRole("button", { name: "More" }).click()
      await page.getByRole("menuitem", { name: "History" }).click()
      await page.locator(".project-history-item").first().waitFor()
      await page.locator(".project-history-item").first().hover()
    },
    sources: [
      "src/desktop/issues/ui/project-history.tsx",
      "src/desktop/issues/ui/project-history.css",
    ],
  },
  {
    name: "project-browser-history-empty",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openProjectBrowser(page)
      await page.evaluate(() => {
        window.__coherenceNoHistory = true
      })
      await page.getByRole("button", { name: "More" }).click()
      await page.getByRole("menuitem", { name: "History" }).click()
      await page.getByText("No history yet").waitFor()
    },
    sources: [
      "src/desktop/issues/ui/project-history.tsx",
      "src/desktop/issues/ui/project-history.css",
    ],
  },
  {
    name: "project-browser-private",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openProjectBrowser(page)
      await page.getByRole("button", { name: "Private browsing" }).click()
      await page.locator(".project-tab[data-private]").waitFor()
    },
    sources: [
      "src/desktop/browser/browser-surface.tsx",
      "src/desktop/issues/ui/project-page.css",
      "src/desktop/issues/ui/browser-tab.tsx",
      "src/desktop/issues/ui/project-page.tsx",
      "src/desktop/issues/ui/tab-button.tsx",
      "src/desktop/issues/ui/tab-faces.tsx",
      "src/desktop/issues/ui/tab-label.tsx",
      "src/desktop/issues/ui/tab-list.tsx",
      "src/desktop/issues/ui/tab-strip.tsx",
    ],
  },
  {
    name: "setup-handoff-not-saved",
    page: "/__lightbox/?state=onboarding-setup-gate--handoff-failed-screens--setup-not-saved-true",
    ready: '.nessa-setup-sheet [data-slot="empty-state"]',
    size: { width: 1800, height: 1000 },
    scope: ".nessa-setup-sheet",
    sources: [
      "src/onboarding/fixture/preview.states.tsx",
      "src/onboarding/ui/setup-gate.tsx",
      "src/onboarding/application/setup-recovery.ts",
    ],
  },
  {
    name: "setup-handoff-close-failed",
    page: "/__lightbox/?state=onboarding-setup-gate--handoff-failed-screens--window-would-not-close-false",
    ready: '.nessa-setup-sheet [data-slot="empty-state"]',
    size: { width: 1800, height: 1000 },
    scope: ".nessa-setup-sheet",
    sources: [
      "src/onboarding/fixture/preview.states.tsx",
      "src/onboarding/ui/setup-gate.tsx",
      "src/onboarding/application/setup-recovery.ts",
    ],
  },
  {
    name: "app-setup-sheet-small-app",
    page: "/__lightbox/?state=apps-setup-sheet--small-app",
    ready: "[data-setup-sheet]",
    size: { width: 1280, height: 860 },
    sources: [
      "src/desktop/installed-apps/ui/ask-cards.",
      "src/desktop/installed-apps/ui/setup-sheet.tsx",
      "src/desktop/installed-apps/ui/setup-sheet.css",
      "src/desktop/installed-apps/ui/setup-sheet.states.tsx",
      "src/desktop/installed-apps/model/setup-sheet.ts",
    ],
  },
  {
    name: "app-setup-sheet-big-app",
    page: "/__lightbox/?state=apps-setup-sheet--big-app",
    ready: "[data-setup-sheet]",
    size: { width: 1280, height: 860 },
    sources: [
      "src/desktop/installed-apps/ui/ask-cards.",
      "src/desktop/installed-apps/ui/setup-sheet.tsx",
      "src/desktop/installed-apps/ui/setup-sheet.css",
      "src/desktop/installed-apps/ui/setup-sheet.states.tsx",
      "src/desktop/installed-apps/model/setup-sheet.ts",
    ],
  },
  {
    name: "app-setup-sheet-changes-agents",
    page: "/__lightbox/?state=apps-setup-sheet--changes-agents",
    ready: "[data-setup-sheet]",
    size: { width: 1280, height: 860 },
    sources: [
      "src/desktop/installed-apps/ui/ask-cards.",
      "src/desktop/installed-apps/ui/setup-sheet.tsx",
      "src/desktop/installed-apps/ui/setup-sheet.css",
      "src/desktop/installed-apps/ui/setup-sheet.states.tsx",
      "src/desktop/installed-apps/model/setup-sheet.ts",
    ],
  },
  {
    name: "app-setup-sheet-changes-projects",
    page: "/__lightbox/?state=apps-setup-sheet--changes-projects",
    ready: "[data-setup-sheet]",
    size: { width: 1280, height: 860 },
    sources: [
      "src/desktop/installed-apps/ui/ask-cards.",
      "src/desktop/installed-apps/ui/setup-sheet.tsx",
      "src/desktop/installed-apps/ui/setup-sheet.css",
      "src/desktop/installed-apps/ui/setup-sheet.states.tsx",
      "src/desktop/installed-apps/model/setup-sheet.ts",
    ],
  },
  {
    name: "app-setup-sheet-allows-everything",
    page: "/__lightbox/?state=apps-setup-sheet--allows-everything",
    ready: "[data-setup-sheet]",
    size: { width: 1280, height: 860 },
    sources: [
      "src/desktop/installed-apps/ui/ask-cards.",
      "src/desktop/installed-apps/ui/setup-sheet.tsx",
      "src/desktop/installed-apps/ui/setup-sheet.css",
      "src/desktop/installed-apps/ui/setup-sheet.states.tsx",
      "src/desktop/installed-apps/model/setup-sheet.ts",
    ],
  },
  {
    name: "app-setup-sheet-unknown-ask",
    page: "/__lightbox/?state=apps-setup-sheet--unknown-ask",
    ready: "[data-setup-sheet]",
    size: { width: 1280, height: 860 },
    sources: [
      "src/desktop/installed-apps/ui/ask-cards.",
      "src/desktop/installed-apps/ui/setup-sheet.tsx",
      "src/desktop/installed-apps/ui/setup-sheet.css",
      "src/desktop/installed-apps/ui/setup-sheet.states.tsx",
      "src/desktop/installed-apps/model/setup-sheet.ts",
    ],
  },
  {
    name: "app-setup-sheet-update",
    page: "/__lightbox/?state=apps-setup-sheet--update-asks-again",
    ready: "[data-setup-sheet]",
    size: { width: 1280, height: 860 },
    sources: [
      "src/desktop/installed-apps/ui/ask-cards.",
      "src/desktop/installed-apps/ui/setup-sheet.tsx",
      "src/desktop/installed-apps/ui/setup-sheet.css",
      "src/desktop/installed-apps/ui/setup-sheet.states.tsx",
      "src/desktop/installed-apps/model/setup-sheet.ts",
    ],
  },
  {
    name: "app-setup-sheet-group-apart",
    page: "/__lightbox/?state=apps-setup-sheet--update-group-apart",
    ready: "[data-setup-sheet]",
    size: { width: 1280, height: 860 },
    sources: [
      "src/desktop/installed-apps/ui/ask-cards.",
      "src/desktop/installed-apps/ui/setup-sheet.tsx",
      "src/desktop/installed-apps/ui/setup-sheet.css",
      "src/desktop/installed-apps/ui/setup-sheet.states.tsx",
      "src/desktop/installed-apps/model/setup-sheet.ts",
    ],
  },
  {
    name: "app-setup-sheet-lends-tools",
    page: "/__lightbox/?state=apps-setup-sheet--lends-tools",
    ready: "[data-setup-sheet]",
    size: { width: 1280, height: 860 },
    sources: [
      "src/desktop/installed-apps/ui/ask-cards.",
      "src/desktop/installed-apps/ui/setup-sheet.tsx",
      "src/desktop/installed-apps/ui/setup-sheet.css",
      "src/desktop/installed-apps/ui/setup-sheet.states.tsx",
      "src/desktop/installed-apps/model/setup-sheet.ts",
    ],
  },
  {
    name: "app-setup-sheet-lends-many-tools",
    page: "/__lightbox/?state=apps-setup-sheet--lends-many-tools",
    ready: "[data-setup-sheet]",
    size: { width: 1280, height: 860 },
    sources: [
      "src/desktop/installed-apps/ui/ask-cards.",
      "src/desktop/installed-apps/ui/setup-sheet.tsx",
      "src/desktop/installed-apps/ui/setup-sheet.css",
      "src/desktop/installed-apps/ui/setup-sheet.states.tsx",
      "src/desktop/installed-apps/model/setup-sheet.ts",
    ],
  },
  {
    name: "app-setup-sheet-blocked",
    page: "/__lightbox/?state=apps-setup-sheet--blocked",
    ready: "[data-setup-sheet]",
    size: { width: 1280, height: 860 },
    sources: [
      "src/desktop/installed-apps/ui/ask-cards.",
      "src/desktop/installed-apps/ui/setup-sheet.tsx",
      "src/desktop/installed-apps/ui/setup-sheet.css",
      "src/desktop/installed-apps/ui/setup-sheet.states.tsx",
      "src/desktop/installed-apps/model/setup-sheet.ts",
    ],
  },
  {
    name: "browser-card-read",
    page: "/__lightbox/?state=transcript-approval-card--browser-read",
    ready: ".workspace-approval-head",
    size: { width: 1280, height: 800 },
    sources: [
      "src/desktop/workspace/ui/transcript/browser-approval.tsx",
      "src/desktop/workspace/ui/transcript/browser-approval.css",
      "src/desktop/workspace/ui/transcript/approval-card.states.tsx",
    ],
  },
  {
    name: "browser-card-open",
    page: "/__lightbox/?state=transcript-approval-card--browser-open",
    ready: ".workspace-approval-head",
    size: { width: 1280, height: 800 },
    sources: [
      "src/desktop/workspace/ui/transcript/browser-approval.tsx",
      "src/desktop/workspace/ui/transcript/browser-approval.css",
      "src/desktop/workspace/ui/transcript/approval-card.states.tsx",
    ],
  },
  {
    name: "browser-card-act",
    page: "/__lightbox/?state=transcript-approval-card--browser-act",
    ready: ".workspace-approval-head",
    size: { width: 1280, height: 800 },
    sources: [
      "src/desktop/workspace/ui/transcript/browser-approval.tsx",
      "src/desktop/workspace/ui/transcript/browser-approval.css",
      "src/desktop/workspace/ui/transcript/approval-card.states.tsx",
    ],
  },
  {
    name: "browser-card-tab-list",
    page: "/__lightbox/?state=transcript-approval-card--browser-tab-list",
    ready: ".workspace-approval-head",
    size: { width: 1280, height: 800 },
    sources: [
      "src/desktop/workspace/ui/transcript/browser-approval.tsx",
      "src/desktop/workspace/ui/transcript/browser-approval.css",
      "src/desktop/workspace/ui/transcript/approval-card.states.tsx",
    ],
  },
  {
    name: "browser-notice",
    page: "/__lightbox/?state=browser-notices--passkey",
    ready: ".workspace-browser-notice",
    size: { width: 1280, height: 800 },
    sources: [
      "src/desktop/browser/browser-notices.tsx",
      "src/desktop/browser/browser-notices.css",
      "src/desktop/browser/browser-notices.states.tsx",
    ],
  },
  {
    name: "browser-notice-narrow",
    page: "/__lightbox/?state=browser-notices--passkey",
    ready: ".workspace-browser-notice",
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await page.keyboard.press("1")
    },
    check: async (page) =>
      page
        .locator(".workspace-browser-notice")
        .first()
        .evaluate((row) => {
          const icon = row.querySelector("svg")
          const text = row.querySelector(".workspace-browser-notice-text")
          if (!icon || !text) return ["The icon or the words are missing"]
          const range = document.createRange()
          range.selectNodeContents(text)
          const first = range.getClientRects()[0]
          const mark = icon.getBoundingClientRect()
          const centre = mark.top + mark.height / 2
          const cross = row
            .querySelector("[aria-label='Dismiss']")
            ?.getBoundingClientRect()
          const found = []
          if (Math.abs(centre - (first.top + first.bottom) / 2) > 1)
            found.push("The icon is not on the first line of the notice")
          if (!cross || Math.abs(centre - (cross.top + cross.bottom) / 2) > 0.6)
            found.push("Dismiss is not level with the icon")
          return found
        }),
    sources: [
      "src/desktop/browser/browser-notices.tsx",
      "src/desktop/browser/browser-notices.css",
      "src/desktop/browser/browser-notices.states.tsx",
    ],
  },
  {
    name: "browser-tab-bar",
    page: "/__lightbox/?state=transcript-browser-ask--tab-bar",
    ready: ".workspace-browser-ask",
    size: { width: 1280, height: 800 },
    sources: [
      "src/desktop/workspace/ui/transcript/browser-approval.tsx",
      "src/desktop/workspace/ui/transcript/browser-approval.css",
      "src/desktop/workspace/ui/transcript/browser-approval.states.tsx",
    ],
  },
  {
    name: "browser-tab-bar-narrow",
    page: "/__lightbox/?state=transcript-browser-ask--tab-bar",
    ready: ".workspace-browser-ask",
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await page.keyboard.press("1")
    },
    check: async (page) =>
      page
        .locator(".workspace-browser-ask")
        .first()
        .evaluate((row) => {
          const icon = row.querySelector(".workspace-approval-mark")
          const text = row.querySelector(".workspace-browser-ask-head")
          if (!icon || !text) return ["The icon or the words are missing"]
          const range = document.createRange()
          range.selectNodeContents(text)
          const lines = [...range.getClientRects()]
          const first = lines.reduce(
            (top, line) => (line.top < top.top ? line : top),
            lines[0],
          )
          const mark = icon.getBoundingClientRect()
          const centre = mark.top + mark.height / 2
          return centre >= first.top && centre <= first.bottom
            ? []
            : [
                `The icon centre ${centre} is off the first line ${first.top}-${first.bottom}`,
              ]
        }),
    sources: [
      "src/desktop/workspace/ui/transcript/browser-approval.tsx",
      "src/desktop/workspace/ui/transcript/browser-approval.css",
      "src/desktop/workspace/ui/transcript/browser-approval.states.tsx",
    ],
  },
  {
    name: "browser-tab-bar-refused",
    page: "/__lightbox/?state=transcript-browser-ask--tab-bar-answer-refused",
    ready: ".workspace-browser-ask-failure",
    size: { width: 1280, height: 800 },
    check: async (page) =>
      page
        .locator(".workspace-browser-ask")
        .first()
        .evaluate((row) => {
          const failure = row.querySelector(".workspace-browser-ask-failure")
          const head = row.querySelector(".workspace-browser-ask-head > :first-child")
          if (!failure || !head) return ["The head or the failure line is missing"]
          const left = (node) => {
            const range = document.createRange()
            range.selectNodeContents(node)
            return Math.min(...[...range.getClientRects()].map((line) => line.left))
          }
          const found = []
          if (Math.abs(left(failure) - left(head)) > 0.5)
            found.push("The failure line does not start where the head text starts")
          const size = (node) => parseFloat(getComputedStyle(node).fontSize)
          if (size(failure) > size(head))
            found.push("The failure line is larger than the head text")
          return found
        }),
    sources: [
      "src/desktop/workspace/ui/transcript/browser-approval.tsx",
      "src/desktop/workspace/ui/transcript/browser-approval.css",
      "src/desktop/workspace/ui/transcript/browser-approval.states.tsx",
    ],
  },
  {
    name: "browser-tab-bar-refused-narrow",
    page: "/__lightbox/?state=transcript-browser-ask--tab-bar-answer-refused",
    ready: ".workspace-browser-ask-failure",
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await page.keyboard.press("1")
    },
    sources: [
      "src/desktop/workspace/ui/transcript/browser-approval.tsx",
      "src/desktop/workspace/ui/transcript/browser-approval.css",
      "src/desktop/workspace/ui/transcript/browser-approval.states.tsx",
    ],
  },
  {
    name: "browser-folded-line-narrow",
    page: "/__lightbox/?state=transcript-browser-ask--folded-after-answers",
    ready: ".workspace-approval-folded",
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await page.keyboard.press("1")
    },
    check: async (page) =>
      page
        .locator(".workspace-approval-folded")
        .first()
        .evaluate((row) => {
          const icon = row.querySelector("svg")
          const text = row.querySelector("span")
          if (!icon || !text) return ["The icon or the words are missing"]
          const range = document.createRange()
          range.selectNodeContents(text)
          const lines = [...range.getClientRects()]
          const first = lines.reduce(
            (top, line) => (line.top < top.top ? line : top),
            lines[0],
          )
          const mark = icon.getBoundingClientRect()
          const centre = mark.top + mark.height / 2
          return centre >= first.top && centre <= first.bottom
            ? []
            : [
                `The icon centre ${centre} is off the first line ${first.top}-${first.bottom}`,
              ]
        }),
    sources: [
      "src/desktop/workspace/ui/transcript/browser-approval.tsx",
      "src/desktop/workspace/ui/transcript/browser-approval.css",
      "src/desktop/workspace/ui/transcript/browser-approval.states.tsx",
    ],
  },
  {
    name: "browser-folded-line",
    page: "/__lightbox/?state=transcript-browser-ask--folded-after-answers",
    ready: ".workspace-approval-folded",
    size: { width: 1280, height: 800 },
    sources: [
      "src/desktop/workspace/ui/transcript/browser-approval.tsx",
      "src/desktop/workspace/ui/transcript/browser-approval.css",
      "src/desktop/workspace/ui/transcript/browser-approval.states.tsx",
    ],
  },
  {
    name: "agent-card-login-expired",
    page: "/__lightbox/?state=agents-setup-and-recovery-cards--login-expired",
    ready: ".agent-mark-card-mark",
    size: { width: 1280, height: 800 },
    sources: [
      "src/provider-authentication/ui/agent-mark-card.tsx",
      "src/provider-authentication/ui/agent-mark-card.css",
      "src/provider-authentication/ui/agent-mark-card.states.tsx",
    ],
  },
  {
    name: "agent-card-opening-refused",
    page: "/__lightbox/?state=agents-setup-and-recovery-cards--opening-refused",
    ready: ".agent-mark-card-mark",
    size: { width: 1280, height: 800 },
    sources: [
      "src/provider-authentication/ui/agent-mark-card.tsx",
      "src/provider-authentication/ui/agent-mark-card.css",
      "src/provider-authentication/ui/agent-mark-card.states.tsx",
    ],
  },
  {
    name: "agent-card-not-signed-in-narrow",
    page: "/__lightbox/?state=agents-setup-and-recovery-cards--not-signed-in",
    ready: ".agent-mark-card-mark",
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await page.keyboard.press("1")
    },
    check: async (page) =>
      narrowCardFindings(await readCardParts(page.locator(".agent-mark-card").first())),
    sources: [
      "src/provider-authentication/ui/agent-mark-card.tsx",
      "src/provider-authentication/ui/agent-mark-card.css",
      "src/provider-authentication/ui/agent-mark-card.states.tsx",
    ],
  },
  {
    name: "setup-agent-picker",
    page: "/setup-preview.html",
    ready: ".nessa-setup-window",
    size: { width: 1280, height: 860 },
    open: async (page) => {
      await page.getByRole("button", { name: "Get started" }).click()
      await page.getByRole("heading", { name: "Choose an agent" }).waitFor()
      await page.getByRole("button", { name: "Codex, not installed" }).waitFor()
      await page.getByRole("button", { name: "Antigravity", exact: true }).click()
    },
    sources: [
      "setup-preview.html",
      "src/onboarding/fixture/preview.tsx",
      "src/onboarding/ui/agent-mark.tsx",
      "src/onboarding/ui/onboarding.tsx",
      "src/onboarding/ui/setup-chrome.tsx",
      "src/onboarding/ui/setup-gate.tsx",
    ],
  },
  {
    name: "issues-all-tasks",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.keyboard.press(keys.settings)
      await page.locator(css.settingsCategory, { hasText: "Workspace" }).click()
      await page.getByRole("button", { name: "Layout", exact: true }).click()
      await page.getByRole("menuitemradio", { name: "Issues", exact: true }).click()
      await page.getByRole("button", { name: "Back to nessa Studio" }).first().click()
      await page.locator(css.settings).waitFor({ state: "detached" })
      await page.locator(".issues-side-nav button", { hasText: "Tasks" }).first().click()
      await page.getByRole("region", { name: "Tasks", exact: true }).waitFor()
    },
    sources: ["src/desktop/issues/ui/issues-all.tsx"],
  },
  {
    name: "issues-task-page",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.keyboard.press(keys.settings)
      await page.locator(css.settingsCategory, { hasText: "Workspace" }).click()
      await page.getByRole("button", { name: "Layout", exact: true }).click()
      await page.getByRole("menuitemradio", { name: "Issues", exact: true }).click()
      await page.getByRole("button", { name: "Back to nessa Studio" }).first().click()
      await page.locator(css.settings).waitFor({ state: "detached" })
      await page.locator(".issues-side-nav button", { hasText: "Tasks" }).first().click()
      await page.getByRole("region", { name: "Tasks", exact: true }).waitFor()
      await page.locator('[id^="issue-row-"]').first().click()
      await page.locator(".issues-view[data-showing=page] .issue-detail").waitFor()
    },
    sources: [
      "src/desktop/issues/ui/issue-texts.tsx",
      "src/desktop/issues/ui/issue-page.tsx",
      "src/desktop/issues/ui/issues-view.tsx",
      "src/desktop/issues/ui/issue-detail.tsx",
      "src/desktop/issues/ui/thread-picker.tsx",
    ],
  },
  {
    name: "projects-page",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await chooseIssuesLayout(page)
      await page.locator(".issues-side .issues-side-row[aria-label='Projects']").click()
      await page.locator(".projects-card").first().waitFor()
    },
    sources: [
      "src/desktop/issues/ui/projects-page.",
      "src/desktop/issues/ui/pinned-projects.",
      "src/desktop/ui/folder/",
      "src/desktop/issues/ui/issues-sidebar.",
      "src/desktop/issues/ui/general-tabs.tsx",
      "src/desktop/issues/ui/issues-layout.tsx",
      "src/desktop/ui/app-face/",
    ],
  },
  {
    name: "project-parked",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openProjectBrowser(page)
      await page.locator(".project-browser").click({ position: { x: 4, y: 4 } })
      await page.keyboard.press("Alt+ControlOrMeta+p")
      await page.locator(".project-park-pill").click()
      await page.locator(".project-park-row").first().waitFor()
    },
    sources: [
      "src/desktop/issues/ui/parked-dock.tsx",
      "src/desktop/issues/model/parked-tabs.ts",
      "src/desktop/browser/address-bar.",
    ],
  },
  {
    name: "quick-switcher",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.evaluate(() => document.activeElement?.blur())
      await page.keyboard.press("ControlOrMeta+k")
      await page.locator(".workspace-switcher").waitFor()
    },
    sources: [
      "src/desktop/workspace/ui/quick-switcher/",
      "src/desktop/workspace/ui/terminals/terminal-icon.",
      "src/desktop/workspace/ui/chrome/agent-tile.tsx",
    ],
  },
  {
    name: "new-project",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      const head = page.locator(`${css.sidebar} .workspace-section-head`).first()
      await head.hover()
      await head.locator(".workspace-section-add").click()
      await page.locator(css.newProject).waitFor()
    },
    sources: ["src/desktop/workspace/ui/channel-creation/"],
  },
  {
    name: "agents-peek",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator(`${css.sidebar} .agents-overview-entry`).first().click()
      await page.locator("[data-overview-item]").first().click()
      await page.locator(css.peekConversation).waitFor()
    },
    sources: [
      "src/desktop/workspace/ui/overview/",
      "src/desktop/workspace/ui/transcript/approval-request.tsx",
      "src/desktop/workspace/ui/transcript/approval-card.css",
    ],
  },
  ...[
    "served",
    "admin",
    "stale",
    "ofOneStale",
    "ofOne",
    "old",
    "partial",
    "noView",
    "notConfigured",
    "failed",
  ].map((state) => ({
    name: `enterprise-${state}`,
    page: `/enterprise-preview.html?state=${state}`,
    ready: "[data-settings-enterprise] > *",
    size: { width: 760, height: 900 },
    sources: [
      "enterprise-preview.html",
      "src/desktop/settings/enterprise/ui/enterprise-page.tsx",
      "src/desktop/settings/enterprise/ui/enterprise-tab.tsx",
      "src/desktop/settings/enterprise/ui/enterprise-context.tsx",
      "src/desktop/settings/enterprise/ui/admin-sections.tsx",
      "src/desktop/settings/enterprise/ui/dialog-step.tsx",
      "src/desktop/settings/enterprise/ui/enterprise-admin-context.tsx",
      "src/desktop/settings/enterprise/ui/join-dialog.tsx",
      "src/desktop/settings/enterprise/model/admin-refusals.ts",
      "src/desktop/settings/enterprise/fixture/preview-admin.ts",
      "src/desktop/settings/enterprise/ui/enterprise.css",
      "src/desktop/settings/enterprise/fixture/preview.tsx",
      "src/desktop/settings/enterprise/fixture/states.ts",
      "src/desktop/teams/ui/read-failure.tsx",
      "src/desktop/settings/enterprise/model/enterprise-page.ts",
    ],
  })),
  {
    name: "enterprise-invite-dialog",
    page: "/enterprise-preview.html?state=admin",
    ready: "[data-settings-enterprise] > *",
    size: { width: 760, height: 900 },
    open: async (page) => {
      await page.locator('button[aria-label="Invite an organization"]').click()
      await page.locator(".enterprise-dialog").waitFor()
    },
    sources: [
      "src/desktop/settings/enterprise/ui/admin-sections.tsx",
      "src/desktop/settings/enterprise/ui/dialog-step.tsx",
      "src/desktop/settings/enterprise/ui/enterprise.css",
    ],
  },
  {
    name: "enterprise-addadmin-dialog",
    page: "/enterprise-preview.html?state=admin",
    ready: "[data-settings-enterprise] > *",
    size: { width: 760, height: 900 },
    open: async (page) => {
      await page
        .locator('button[aria-label="Add enterprise admin"]:not([disabled])')
        .click()
      await page.locator(".enterprise-dialog").waitFor()
      await page.getByRole("radio").first().click()
    },
    sources: [
      "src/desktop/settings/enterprise/ui/admin-sections.tsx",
      "src/desktop/settings/enterprise/ui/dialog-step.tsx",
      "src/desktop/settings/enterprise/ui/enterprise.css",
    ],
  },
  {
    name: "enterprise-confirming",
    page: "/enterprise-preview.html?state=confirming",
    ready: "[data-settings-enterprise] > *",
    size: { width: 760, height: 900 },
    open: async (page) => {
      await page.getByRole("button", { name: "Withdraw" }).click()
      await page.locator(".enterprise-signing-in").waitFor()
    },
    sources: [
      "src/desktop/settings/enterprise/ui/admin-changes.tsx",
      "src/desktop/settings/enterprise/ui/enterprise.css",
    ],
  },
  {
    name: "enterprise-confirming-dialog",
    page: "/enterprise-preview.html?state=confirming",
    ready: "[data-settings-enterprise] > *",
    size: { width: 760, height: 900 },
    open: async (page) => {
      await page.locator('button[aria-label="Invite an organization"]').click()
      await page.getByLabel("Organization name").fill("Harbor Research")
      await page.getByRole("button", { name: "Create invite" }).click()
      await page.locator(".enterprise-signing-in").waitFor()
    },
    sources: [
      "src/desktop/settings/enterprise/ui/admin-changes.tsx",
      "src/desktop/settings/enterprise/ui/dialog-step.tsx",
      "src/desktop/settings/enterprise/ui/enterprise.css",
    ],
  },
  {
    name: "enterprise-join-dialog",
    page: "/enterprise-preview.html?state=join",
    ready: "[data-settings-enterprise] > *",
    size: { width: 760, height: 900 },
    open: async (page) => {
      await page.getByRole("button", { name: "Join an enterprise…" }).click()
      await page.locator(".enterprise-dialog").waitFor()
    },
    sources: [
      "src/desktop/settings/enterprise/ui/join-dialog.tsx",
      "src/desktop/settings/enterprise/ui/dialog-step.tsx",
      "src/desktop/settings/enterprise/ui/enterprise.css",
    ],
  },
  ...["org", "org-leave"].map((view) => ({
    name: `enterprise-${view}`,
    page: "/enterprise-preview.html?state=served",
    ready: "[data-settings-enterprise] > *",
    size: { width: 760, height: 900 },
    open: async (page) => {
      await page.locator("[data-organization] button.teams-item").first().click()
      await page.locator('[data-enterprise="org"]').waitFor()
      await page.getByRole("switch").first().waitFor()
      if (view === "org") return
      await page.getByRole("button", { name: /actions$/ }).click()
      await page.getByRole("menuitem", { name: "Leave enterprise…" }).click()
      await page.getByRole("dialog").waitFor()
    },
    sources: [
      "enterprise-preview.html",
      "src/desktop/settings/enterprise/ui/enterprise-org-page.tsx",
      "src/desktop/settings/enterprise/ui/parts.tsx",
      "src/desktop/settings/enterprise/ui/enterprise-tab.tsx",
      "src/desktop/settings/enterprise/ui/enterprise.css",
      "src/desktop/settings/enterprise/fixture/preview.tsx",
      "src/desktop/settings/enterprise/model/org-edit.ts",
    ],
  })),
  teams("list", ["teams-list.tsx"]),
  teams(
    "team",
    [
      "team-page.tsx",
      "people-section.tsx",
      "profiles-section.tsx",
      "src/desktop/settings/ui/teams-tab.tsx",
    ],
    "&team=design",
  ),
  {
    ...teams(
      "profile-sheet",
      ["profiles-section.tsx", "src/desktop/ui/catalogue-model-picker.tsx"],
      "&team=design",
    ),
    page: `${teamsPreview.page}?view=team&team=design`,
    open: async (page) => {
      await page.getByRole("button", { name: "Add profile" }).click()
      await page.getByRole("dialog", { name: "New profile" }).waitFor()
    },
  },
  {
    ...teams(
      "profile-model-missing",
      ["profiles-section.tsx", "src/desktop/teams/model/team-profiles.ts"],
      "&team=design",
    ),
    page: `${teamsPreview.page}?view=team&team=design`,
    open: async (page) => {
      await page.getByRole("button", { name: "Actions for Drafter" }).click()
      await page.getByRole("menuitem", { name: "Edit" }).click()
      await page.getByRole("dialog", { name: "Edit profile" }).waitFor()
      await page.waitForTimeout(400)
    },
  },
  {
    ...teams("invites", ["people-page.tsx", "invites-section.tsx"]),
    page: `${teamsPreview.page}?view=people&invites=waiting`,
    open: async (page) => {
      await page.getByText("Invited", { exact: false }).first().click()
      await page.locator("[data-invite-row]").first().waitFor()
    },
  },
  {
    ...teams("invite-dialog", ["invites-section.tsx"]),
    page: `${teamsPreview.page}?view=people&invites=waiting`,
    open: async (page) => {
      await page.getByRole("button", { name: "Invite…" }).click()
      await page.getByRole("dialog", { name: "Invite someone" }).waitFor()
    },
  },
  teams("access", ["project-access.tsx"]),
  teams("owner", ["owner-choices.tsx", "radio-list.tsx"]),
  ...[
    "cloud",
    "listed",
    "not-serving",
    "profiles",
    "create",
    "confirm",
    "review-update",
    "working",
    "undone",
    "verifying",
    "stopped",
    "ready",
  ].map(awsSetup),
  {
    name: "usage-and-limits",
    page: `/${costLimits.page}`,
    ready: css.workspace,
    size: { width: 1180, height: 900 },
    open: async (page) => {
      await openTeamsTab(page, costLimits.tab)
      await page.locator(costLimits.row).first().waitFor()
    },
    check: usageTableFindings,
    sources: [
      "src/desktop/usage/ui/usage-view.tsx",
      "src/desktop/usage/ui/limit-cell.tsx",
      "src/desktop/usage/ui/usage.css",
      "src/desktop/settings/ui/usage-tab.tsx",
      "src/desktop/settings/ui/settings.css",
      "src/desktop/settings/ui/settings-tabs.tsx",
      "src/desktop/settings/ui/teams-context.tsx",
      "src/desktop/ui/choice-menu.tsx",
      "src/desktop/main.tsx",
    ],
  },
  {
    name: "cost-limit-editor",
    page: `/${costLimits.page}`,
    ready: css.workspace,
    size: { width: 1180, height: 900 },
    open: async (page) => {
      await openTeamsTab(page, costLimits.tab)
      await page.locator(`${costLimits.row} ${costLimits.cell}`).first().click()
      await page.locator(costLimits.editor).getByRole("textbox").waitFor()
    },
    sources: ["src/desktop/usage/ui/limit-editor.tsx"],
  },
  {
    name: "organization-cost-limit-editor",
    page: `/${costLimits.page}`,
    ready: css.workspace,
    size: { width: 1180, height: 900 },
    open: async (page) => {
      await openTeamsTab(page, costLimits.tab)
      await page.locator(costLimits.row).first().waitFor()
      await page.locator(costLimits.cap).click()
      await page.locator(costLimits.editor).getByRole("textbox").waitFor()
    },
    sources: ["src/desktop/usage/ui/limit-editor.tsx"],
  },
  {
    name: "team-cost-limit",
    page: `/${costLimits.page}`,
    ready: css.workspace,
    size: { width: 1180, height: 900 },
    open: async (page) => {
      await openTeamsTab(page, costLimits.allTeams)
      await page
        .locator(".settings-teams .teams-list")
        .getByText("Design", { exact: true })
        .click()
      await page.locator(costLimits.section).waitFor()
    },
    sources: [
      "src/desktop/usage/ui/cost-limit-section.tsx",
      "src/desktop/teams/ui/team-page.tsx",
      "src/desktop/settings/ui/teams-tab.tsx",
    ],
  },
  {
    name: "usage-limits-unread",
    page: `/${costLimits.page}?state=limits-down`,
    ready: css.workspace,
    size: { width: 1180, height: 900 },
    open: async (page) => {
      await openTeamsTab(page, costLimits.tab)
      await page.locator(costLimits.row).first().waitFor()
      await page.locator(costLimits.usage).getByText("Try again").waitFor()
    },
    sources: ["src/desktop/usage/ui/usage-view.tsx"],
  },
  {
    ...teams("team", ["model-keys-section.tsx"], "&team=design"),
    name: "team-model-keys",
    open: async (page) => {
      await page
        .locator("[data-model-keys] [data-model-key]")
        .first()
        .scrollIntoViewIfNeeded()
    },
  },
  {
    ...teams("team", ["model-keys-section.tsx"], "&team=design"),
    name: "team-model-key-sheet",
    open: async (page) => {
      await page.getByRole("button", { name: "Add the Anthropic key" }).click()
      await page.locator("[data-model-key-sheet]").waitFor()
    },
  },
  {
    name: "team-cost-limit-unread",
    page: `/${costLimits.page}?state=limits-down`,
    ready: css.workspace,
    size: { width: 1180, height: 900 },
    open: async (page) => {
      await openTeamsTab(page, costLimits.allTeams)
      await page
        .locator(".settings-teams .teams-list")
        .getByText("Design", { exact: true })
        .click()
      await page.locator(costLimits.section).getByText("Try again").waitFor()
    },
    sources: ["src/desktop/usage/ui/cost-limit-section.tsx"],
  },
  ...selectionScreens,
  {
    name: "turn-outcomes",
    page: turnOutcomesPage("outcomes"),
    ready: costLimits.stop,
    scope: css.transcript,
    size: { width: 1280, height: 1400 },
    open: settleChat,
    check: async (page) => {
      const [words, button] = await page
        .locator(costLimits.stop)
        .first()
        .evaluate((row) =>
          [row.querySelector("span"), row.querySelector("button")].map((node) => {
            if (!node) return null
            const box = node.getBoundingClientRect()
            return box.top + box.height / 2
          }),
        )
      if (words === null) return ["the cost limit line has no words"]
      if (button === null) return ["the cost limit line has no Change limit button"]
      if (Math.abs(words - button) > 0.5)
        return [
          `the cost limit words sit ${(button - words).toFixed(1)}px off Change limit`,
        ]
      return []
    },
    sources: [
      "src/desktop/usage/ui/cost-limit-line.tsx",
      "src/desktop/workspace/ui/transcript/message.tsx",
      "src/desktop/workspace/ui/transcript/transcript.css",
    ],
  },
]

async function openLibrary(page) {
  await page.locator(".library-entry").first().click()
  await page.locator("[data-library-page] [data-library-card]").first().waitFor()
}

async function chooseIssuesLayout(page) {
  await page.keyboard.press(keys.settings)
  await page.locator(css.settingsCategory, { hasText: "Workspace" }).click()
  await page.getByRole("button", { name: "Layout", exact: true }).click()
  await page.getByRole("menuitemradio", { name: "Issues", exact: true }).click()
  await page.getByRole("button", { name: "Back to nessa Studio" }).first().click()
  await page.locator(css.settings).waitFor({ state: "detached" })
}

async function openProjectNewTab(page) {
  await chooseIssuesLayout(page)
  await page.locator(css.issuesProjectRow).first().click()
  await page.locator(css.projectPage).waitFor()
  await page.locator(".issues-add").first().click()
  await page.locator(".project-new-tab-field input").waitFor()
}

async function openProjectBrowser(page) {
  await openProjectNewTab(page)
  await answerBrowserPane(page)
  await page.locator(".project-new-tab-field input").fill("example.com")
  await page.keyboard.press("Enter")
  const address = page.locator('.project-browser button[aria-label="Web address"]')
  await address.waitFor()
  await page.waitForFunction(
    (button) => button?.getAttribute("data-url") === "https://example.com/",
    await address.elementHandle(),
  )
}

async function dragBrowserBeside(page) {
  const tab = page.locator('.project-tabs [role="tab"][data-tab^="web:"]')
  await page.locator('.project-tabs [role="tab"]').first().click()
  const pane = page.locator(".project-chat [data-pane-key]").first()
  await pane.waitFor()
  const from = await tab.boundingBox()
  const to = await pane.boundingBox()
  await page.mouse.move(from.x + 40, from.y + from.height / 2)
  await page.mouse.down()
  await page.waitForTimeout(120)
  await page.mouse.move(from.x + 60, from.y + 60, { steps: 4 })
  await page.mouse.move(to.x + to.width * 0.9, to.y + to.height / 2, { steps: 10 })
  await page.locator(".split-panes-placeholder").waitFor()
  await page.mouse.up()
  await page.locator(".workspace-browser-pane .project-browser").waitFor()
}

async function answerBrowserPane(page) {
  await page.evaluate(() => {
    let callbacks = 0
    window.__TAURI_INTERNALS__ = {
      transformCallback: () => ++callbacks,
      invoke: (command, args) => {
        if (command === "browser_everyday" && args.query.kind === "downloads")
          return Promise.resolve({
            kind: "downloads",
            rows: [
              { id: "d1", name: "quarterly-report.pdf", state: "saved", canOpen: true },
              { id: "d2", name: "design-assets.zip", state: "saving", canOpen: false },
              { id: "d3", name: "installer.dmg", state: "failed", canOpen: false },
            ],
          })
        if (command === "browser_everyday" && args.query.kind === "historyList") {
          const at = new Date(2026, 0, 15, 11).getTime()
          const rows = window.__coherenceNoHistory
            ? []
            : [
                { id: "3", url: "https://example.com/", title: "Example Domain", at },
                {
                  id: "2",
                  url: "https://docs.example.org/guide",
                  title: "Guide",
                  at: at - 3e6,
                },
                { id: "1", url: "https://news.example.net/", title: "", at: at - 9e7 },
              ]
          return Promise.resolve({ kind: "visits", rows, more: false })
        }
        if (command !== "preview_pane")
          return Promise.reject(new Error(`no host for ${command}`))
        if (args.action.kind === "close" || args.action.kind === "place")
          return Promise.resolve(null)
        return Promise.resolve({
          url: "https://example.com/",
          favicon: null,
          faviconSettled: true,
          title: "Example Domain",
          color: "#0d1117",
          audible: false,
          snapshot: null,
          canGoBack: false,
          canGoForward: false,
        })
      },
    }
  })
}

const usageColumns = ["", "Cost", "Limit", ""]
const usageCounts = /Chats started|Tasks created|Tasks closed/

async function usageTable(page, view) {
  const table = await page.locator(costLimits.usage).evaluate((usage) => {
    const rows = [...usage.querySelectorAll('[role="row"]')]
    const table = usage.querySelector('[role="table"]')
    return {
      text: usage.innerText,
      overflow: table ? table.scrollWidth - table.clientWidth : -1,
      rows: rows.map((row) => ({
        cells: [...row.children].filter((cell) => cell.getAttribute("role")).length,
        tracks: getComputedStyle(row).gridTemplateColumns.split(" ").length,
        name: row.getAttribute("data-usage-row"),
      })),
      headers: [...usage.querySelectorAll('[role="columnheader"]')].map((each) =>
        each.textContent.trim(),
      ),
    }
  })
  const findings = []
  if (table.headers.join("|") !== usageColumns.join("|"))
    findings.push(`${view}: columns are ${JSON.stringify(table.headers)}`)
  if (usageCounts.test(table.text)) findings.push(`${view}: shows chat or task counts`)
  for (const row of table.rows)
    if (row.cells !== usageColumns.length || row.tracks !== usageColumns.length)
      findings.push(
        `${view}: row ${row.name ?? "head"} has ${row.cells} cells on ${row.tracks} tracks`,
      )
  if (table.overflow !== 0)
    findings.push(`${view}: table overflows by ${table.overflow}px`)
  return { findings, rows: table.rows.length }
}

async function usageTableFindings(page) {
  const wide = await usageTable(page, "teams at 1180px")
  const findings = [...wide.findings]
  if (!wide.rows) findings.push("teams at 1180px: no rows")
  await page.setViewportSize({ width: 760, height: 900 })
  findings.push(...(await usageTable(page, "teams at 760px")).findings)
  await page.setViewportSize({ width: 1180, height: 900 })
  await page.locator(`${costLimits.row}[data-opens] button`).first().click()
  await page
    .locator(`${costLimits.usage}[data-usage-team]:not([data-usage-team=""])`)
    .waitFor()
  await page.locator(costLimits.row).first().waitFor()
  findings.push(...(await usageTable(page, "people at 1180px")).findings)
  return findings
}

async function openTeamsTab(page, tab) {
  await page.keyboard.press(keys.settings)
  await page.locator('.settings-scope[data-scope="teams"]').click()
  const pageName = tab === "All teams" ? names.teams : tab
  await page
    .locator(".settings-nav-item:not(.settings-result)", { hasText: pageName })
    .click()
}

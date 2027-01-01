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

const chooseShownTheme = (page) =>
  page.evaluate(() => {
    const dark = document.documentElement.classList.contains("dark")
    localStorage.setItem("nessa.desktop.color-scheme", dark ? "dark" : "light")
  })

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
    "src/desktop/settings/ui/spaces-tab.tsx",
  ],
  open: (page) => openAwsSetup(page, state),
})

const joinCardSources = [
  "src/desktop/devices/ui/add-organization.tsx",
  "src/desktop/devices/ui/join-art.tsx",
  "src/desktop/devices/ui/join-organization.css",
  "src/desktop/devices/model/join-organization.ts",
  "src/desktop/workspace/ui/workspace-switcher.",
  "src/desktop/workspace/ui/join-organization-host.",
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
  { name: "at", text: "Use ", then: async (page) => page.keyboard.type("@") },
  {
    name: "at-narrowed",
    text: `Check ${MADE_UP_KEY}`,
    then: async (page) => {
      await page.keyboard.press("Enter")
      await page.getByRole("button", { name: "Use in this chat" }).click()
      await page.locator("[data-key-pill]").first().waitFor()
      await page.keyboard.type("Again with @")
      await page.locator('[data-secret-pick="OPENAI_API_KEY"]').waitFor()
      await page.keyboard.type("opk")
    },
  },
  {
    name: "new",
    text: "Use ",
    then: async (page) => {
      await page.keyboard.type("@vault")
      await page.locator('[data-secret-pick="new"]').click()
    },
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

const pullRequestCode = (name, width, open) => ({
  name: `pull-request-code-${name}`,
  page: "/desktop.html",
  ready: '[aria-label="Show places"]',
  size: { width, height: 800 },
  sources: [
    "src/desktop/github-issues/ui/",
    "src/desktop/github-issues/adapters/in-memory/",
    "src/desktop/ui/change-review.tsx",
    "nessa-ui-revision",
  ],
  open: async (page) => {
    await chooseShownTheme(page)
    await page.reload()
    await page.getByLabel("Show places").first().click()
    await page
      .getByRole("button", { name: /^Issues/ })
      .first()
      .click()
    await page.getByRole("button", { name: "Pull requests" }).click()
    await page
      .getByText(/^Give each running job/)
      .first()
      .click()
    await page.getByRole("button", { name: /^Code, / }).click()
    await page.getByText("271 files").first().waitFor()
    await open(page)
  },
})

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
  await page.getByRole("button", { name: "Pane actions" }).first().click()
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
    await page.getByRole("menuitem", { name: "Hand off…" }).click()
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

const switchTo = async (page, title) => {
  await page.keyboard.press("ControlOrMeta+k")
  await page.locator('[role="dialog"] input').waitFor()
  await page.keyboard.type(title)
  await page
    .getByRole("option", { selected: true })
    .filter({ hasText: title, hasNotText: "new chat" })
    .waitFor()
  await page.keyboard.press("Enter")
}

const openArtifactChat = async (page) => {
  await switchTo(page, "Remove the vault passphrase")
  await page.locator("[data-artifact-chip]").first().waitFor()
}

const openDashboardChat = async (page) => {
  await switchTo(page, "Dashboard of open and closed issues")
  await page.locator('[data-artifact-chip$=".dashboard.json"]').first().click()
  await page.locator("[data-dashboard]").waitFor()
}

const openInvestigationChat = async (page) => {
  await switchTo(page, "Why three checks fail on main")
  await page.locator('[data-artifact-chip$=".investigation.json"]').first().click()
  await page.locator("[data-investigation]").waitFor()
}

const artifactSources = [
  ARTIFACTS,
  "src/desktop/workspace/ui/chat-views/",
  "src/desktop/workspace/adapters/in-memory/sample-artifacts.ts",
]

const liveDocumentSources = [
  "src/desktop/live-docs/",
  "src/desktop/workspace/model/outline-writer.ts",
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
  "src/desktop/devices/ui/devices-view.tsx",
  "src/desktop/devices/ui/ssh-hosts.tsx",
  "src/desktop/settings/ui/item-row.css",
  "src/desktop/settings/ui/settings-controls.tsx",
  "src/desktop/workspace/ui/terminals/command-terminal.tsx",
]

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

async function fromCompanionMenu(page, companion) {
  await page.locator("[data-companions]").first().click()
  await page.locator(`[role=menu] [data-companion="${companion}"]`).click()
}

async function servicesBig(page) {
  await advancedMode(page)
  await chatWithCompanions(page)
  await fromCompanionMenu(page, "/services")
  await page.locator("[data-companion-view] [data-service]").first().waitFor()
  await page.waitForTimeout(400)
}

async function servicesFound(page) {
  await advancedMode(page)
  await chatWithCompanions(page)
  await page.locator('[data-companion="/services"]').click()
  await page.locator("[data-found]").first().waitFor()
  await page.waitForTimeout(400)
}

async function servicesLog(page) {
  await servicesBig(page)
  await page.locator('[data-service="Shop"] .service-open').click()
  await page.locator(".service-log pre").waitFor()
  await page.waitForTimeout(400)
}

const companionSources = [
  "src/desktop/workspace/ui/chat-views/chat-companion.",
  "src/desktop/workspace/ui/panes/composer-companions.tsx",
  "src/desktop/ui/composer.",
  "src/desktop/workspace/adapters/in-memory/sample-app-project.ts",
]

const companionScreens = [
  ...[
    appChats("companion-button", "few&beside=one", chatWithCompanions),
    appChats("companions-several", "few&beside=several", companionsListed),
    appChats("companion-big", "few&beside=one", companionBig),
    {
      ...appChats("companion-narrow", "few&beside=several", companionInAdvanced),
      size: { width: 800, height: 760 },
    },
  ].map((screen) => ({ ...screen, sources: companionSources })),
  {
    ...appChats("companion-button", "few&beside=one", async (page) => {
      await chatWithCompanions(page)
      await page.keyboard.press(keys.settings)
      await page.locator(css.settings).waitFor()
    }),
    name: "settings-over-popup",
    sources: ["src/desktop/settings/ui/over-open-dialog."],
  },
]

async function keysBig(page) {
  await advancedMode(page)
  await chatWithCompanions(page)
  await page.locator('[data-companion="/keys"]').click()
  const big = page.locator('[data-companion-view="keys"]')
  await big.locator(".give-key input").first().waitFor()
  await page.waitForTimeout(400)
}

async function keysHad(page) {
  await keysBig(page)
  const big = page.locator('[data-companion-view="keys"]')
  await big.getByRole("button", { name: "Add a key" }).click()
  const form = big.getByRole("form", { name: "New key" })
  await form.getByLabel("Name for the key").fill("DATABASE_URL")
  await form.getByLabel("Key", { exact: true }).fill("postgres-made-up-0123456789")
  await form.getByRole("button", { name: "Use in this chat" }).click()
  await big.locator("[data-chat-key]").waitFor()
  await page.waitForTimeout(400)
}

async function keyAsked(page) {
  await appChatsTab(page)
  await page
    .getByText("Plan the week before the biology exam", { exact: true })
    .first()
    .click()
  await page.locator(".give-key input").waitFor()
  await page.waitForTimeout(400)
}

const keysScreens = [
  appChats("key-asked", "few&beside=keys", keyAsked),
  appChats("keys", "few&beside=keys", keysHad),
  {
    ...appChats("keys-narrow", "few&beside=keys", keysHad),
    size: { width: 850, height: 760 },
  },
].map((screen) => ({
  ...screen,
  sources: [
    "src/conversation/ui/key-ask.",
    "src/desktop/secrets/",
    "src/desktop/workspace/ui/chat-views/chat-keys.",
    "src/desktop/workspace/adapters/in-memory/sample-app-project.ts",
  ],
}))

async function toolsAsked(page) {
  await advancedMode(page)
  await appChatsTab(page)
  await page
    .getByText("Plan the week before the biology exam", { exact: true })
    .first()
    .click()
  await page.locator(".tools-ask-list").waitFor()
  await page.waitForTimeout(400)
}

async function toolsAdded(page) {
  await toolsAsked(page)
  await page.getByRole("button", { name: "Add 2", exact: true }).click()
  await page.locator('[data-companion-view="services"]').waitFor()
  await page.keyboard.press("Escape")
  await page.getByText("Services and Database added", { exact: true }).waitFor()
  await page.waitForTimeout(400)
}

const toolsScreens = [
  appChats("tools-asked", "few&beside=tools", toolsAsked),
  appChats("tools-added", "few&beside=tools", toolsAdded),
  {
    ...appChats("tools-asked-narrow", "few&beside=tools", toolsAsked),
    size: { width: 700, height: 760 },
  },
].map((screen) => ({
  ...screen,
  sources: [
    "src/desktop/tools/",
    "src/desktop/workspace/ui/transcript/tools-ask.tsx",
    "src/desktop/workspace/adapters/in-memory/sample-app-project.ts",
  ],
}))

async function databaseBig(page) {
  await advancedMode(page)
  await chatWithCompanions(page)
  await fromCompanionMenu(page, "/database")
  const big = page.locator('[data-companion-view="database"]')
  await big.locator("tbody tr").first().waitFor()
  await page.waitForTimeout(400)
  return big
}

async function databaseRow(page) {
  const big = await databaseBig(page)
  await big
    .getByRole("navigation", { name: "Tables" })
    .getByRole("button", { name: "orders" })
    .or(big.getByRole("button", { name: /^Table:/ }))
    .click()
  const choice = page.getByRole("menuitemradio", { name: "orders" })
  if (await choice.isVisible()) await choice.click()
  await big.getByText("1001").first().waitFor()
  await big.getByRole("button", { name: "SQL", exact: true }).click()
  await big.locator("tbody tr").first().click()
  await big.locator("aside dl").waitFor()
  await page.waitForTimeout(400)
}

async function databaseSetBack(page) {
  const big = await databaseBig(page)
  await big.getByRole("button", { name: "Set back…" }).click()
  await page.getByRole("dialog").getByText("is lost").waitFor()
  await page.waitForTimeout(400)
}

async function databaseMissing(page) {
  const big = await databaseBig(page)
  await big.getByRole("button", { name: /^Database:/ }).click()
  await page.getByRole("menuitemradio", { name: "data/history.db" }).click()
  await big.getByText("No copy of history.db").waitFor()
  await page.waitForTimeout(400)
}

const databaseScreens = [
  appChats("database-set-back", "few&beside=copies", databaseSetBack),
  appChats("database-no-copy", "few&beside=copies", databaseMissing),
  appChats("database", "few&beside=database", databaseBig),
  appChats("database-row", "few&beside=database", databaseRow),
  {
    ...appChats("database-narrow", "few&beside=database", databaseRow),
    size: { width: 850, height: 760 },
  },
].map((screen) => ({
  ...screen,
  sources: [
    "src/desktop/databases/",
    "src/desktop/workspace/ui/chat-views/chat-database.",
  ],
}))

async function requestsBig(page) {
  await advancedMode(page)
  await chatWithCompanions(page)
  await page.locator('[data-companion="/requests"]').click()
  const big = page.locator('[data-companion-view="requests"]')
  await big.getByLabel("Address").waitFor()
  await page.waitForTimeout(400)
  return big
}

async function requestsAnswer(page) {
  await chooseShownTheme(page)
  const big = await requestsBig(page)
  await big
    .getByRole("form", { name: "Request" })
    .getByRole("button", { name: "Send" })
    .click()
  await big.getByText("200 OK").waitFor()
  await big.getByText("total_cents").first().waitFor()
  await page.waitForTimeout(400)
}

async function requestsChoice(page) {
  const big = await requestsBig(page)
  await big.getByRole("button", { name: /^Request:/ }).click()
  await page.getByRole("menuitemradio", { name: /Place an order/ }).waitFor()
  await page.waitForTimeout(400)
}

const requestsScreens = [
  appChats("requests", "few&beside=api", requestsBig),
  appChats("requests-answer", "few&beside=api", requestsAnswer),
  {
    ...appChats("requests-narrow", "few&beside=api", requestsAnswer),
    size: { width: 850, height: 760 },
  },
  {
    ...appChats("requests-choice", "few&beside=api", requestsChoice),
    size: { width: 850, height: 760 },
  },
].map((screen) => ({
  ...screen,
  sources: [
    "src/desktop/requests/",
    "src/desktop/workspace/ui/chat-views/chat-requests.",
  ],
}))

const servicesScreens = [
  appChats("services", "few&beside=services", servicesBig),
  appChats("services-found", "few&beside=servers", servicesFound),
  appChats("services-log", "few&beside=services", servicesLog),
  {
    ...appChats("services-narrow", "few&beside=services", servicesLog),
    size: { width: 850, height: 760 },
  },
  {
    ...appChats("services-work-card", "few&beside=services", async (page) => {
      await servicesBig(page)
      await page.locator('[data-run-app="open"]').last().waitFor()
    }),
    size: { width: 800, height: 760 },
  },
].map((screen) => ({
  ...screen,
  sources: [
    "src/desktop/services/",
    "src/desktop/workspace/ui/transcript/work-card.",
    "src/desktop/workspace/ui/transcript/run-app.",
    "src/desktop/workspace/ui/chat-views/chat-services.",
    "src/desktop/workspace/ui/panes/use-services-beside.",
    "src/desktop/workspace/adapters/in-memory/sample-app-project.ts",
  ],
}))

async function simulatorOff(page) {
  await page.locator("[data-session-row]").first().click()
  await page.getByRole("button", { name: "Pane actions" }).first().click()
  await page.getByRole("menuitem", { name: "Open simulator" }).click()
  await page.locator('[data-companion-view="simulator"]').waitFor()
  await page.mouse.move(900, 20)
  await page.waitForTimeout(400)
}

async function simulatorOn(page) {
  await simulatorOff(page)
  await page.getByRole("button", { name: /^Start iPhone/ }).click()
  await page.locator("[data-picture=shown]").waitFor()
  await page.waitForTimeout(600)
}

async function touchOff(page) {
  await simulatorOn(page)
  await page.getByRole("button", { name: "Home", exact: true }).click()
  await page.getByRole("button", { name: "Repair", exact: true }).waitFor()
  await page.mouse.move(900, 20)
  await page.waitForTimeout(400)
}

async function touchRepairing(page) {
  await touchOff(page)
  await page.getByRole("button", { name: "Repair", exact: true }).click()
  await page.getByText("Repairing touch").waitFor()
}

async function duoAt(page, name) {
  await simulatorOff(page)
  await page.locator("[data-picture=shown]").first().waitFor()
  await page.getByRole("button", { name, exact: true }).click()
  await page.mouse.move(900, 20)
  await page.waitForFunction(
    (part) => {
      const canvas = document.querySelector(`.fold-face[data-part="${part}"] canvas`)
      const pen = canvas?.width ? canvas.getContext("2d") : undefined
      const middle = pen?.getImageData(canvas.width / 2, canvas.height / 2, 1, 1).data
      return middle !== undefined && Math.max(...middle.slice(0, 3)) > 0
    },
    name === "Closed" ? "outside" : "right",
  )
  await page.waitForTimeout(700)
}

async function backInChat(page) {
  await page
    .locator('[data-companion-view="simulator"]')
    .getByRole("button", { name: "Close", exact: true })
    .first()
    .click()
  await page.locator(".corner-view[data-shown]").waitFor()
  await page.mouse.move(900, 20)
  await page.waitForTimeout(600)
}

async function smallPhone(page) {
  await simulatorOn(page)
  await backInChat(page)
}

async function smallPhonePointedAt(page) {
  await smallPhone(page)
  await page.locator(".corner-view-open").hover()
  await page.waitForTimeout(300)
}

async function smallDuoAt(page, name) {
  await duoAt(page, name)
  await backInChat(page)
}

async function lookMenu(page) {
  await simulatorOn(page)
  await page.getByRole("button", { name: "Light, dark and text size" }).click()
  await page.getByRole("menuitemradio", { name: "Dark", exact: true }).waitFor()
  await page.waitForTimeout(300)
}

async function agentAccess(page) {
  await simulatorOn(page)
  await page.locator("[data-agent-may]").click()
  await page.getByRole("menuitemradio", { name: /^Can look/ }).waitFor()
  await page.waitForTimeout(300)
}

const simulatorScreens = [
  ["off", "", simulatorOff, { width: 1280, height: 860 }],
  ["on", "", simulatorOn, { width: 1280, height: 860 }],
  ["on-narrow", "", simulatorOn, { width: 800, height: 760 }],
  ["agent-access", "", agentAccess, { width: 1280, height: 860 }],
  ["look", "", lookMenu, { width: 1280, height: 860 }],
  ...["Closed", "Book", "Open"].map((name) => [
    `duo-${name.toLowerCase()}`,
    "?simulatorsOn=duo",
    (page) => duoAt(page, name),
    { width: 1280, height: 860 },
  ]),
  [
    "duo-narrow",
    "?simulatorsOn=duo",
    (page) => duoAt(page, "Book"),
    { width: 800, height: 760 },
  ],
  ["in-chat", "", smallPhone, { width: 1280, height: 860 }],
  ["in-chat-narrow", "", smallPhone, { width: 1110, height: 760 }],
  ["in-chat-pointed-at", "", smallPhonePointedAt, { width: 1280, height: 860 }],
  ...["Closed", "Open"].map((name) => [
    `duo-${name.toLowerCase()}-in-chat`,
    "?simulatorsOn=duo",
    (page) => smallDuoAt(page, name),
    { width: 1280, height: 860 },
  ]),
  ["touch-off", "?simulatorsOn=touch-off", touchOff, { width: 1280, height: 860 }],
  ["touch-off-narrow", "?simulatorsOn=touch-off", touchOff, { width: 800, height: 760 }],
  ["repairing", "?simulatorsOn=touch-off", touchRepairing, { width: 800, height: 760 }],
  [
    "getting-ready",
    "?simulatorsOn=no-helper",
    simulatorOff,
    { width: 1280, height: 860 },
  ],
  ["no-system", "?simulatorsOn=no-system", simulatorOff, { width: 1280, height: 860 }],
].map(([name, search, open, size]) => ({
  name: `simulator-${name}`,
  page: `/desktop.html${search}`,
  ready: css.workspace,
  size,
  open,
  sources: [
    "src/desktop/simulators/",
    "src/desktop/workspace/ui/chat-views/chat-simulator.tsx",
    "src/desktop/workspace/ui/chat-views/chat-corner.",
    "src/desktop/workspace/ui/chat-views/corner-",
    "src/desktop/workspace/ui/chat-views/open-simulator-item.tsx",
  ],
}))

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
  "src/conversation/model/publish-ask.ts",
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
  ["doc-first", "doc-first", shareBox, openNotes, pressShare],
  ["doc-waiting", "doc-waiting", shareBox, openNotes, pressShare],
  ["doc-stopped", "doc-cut", shareBox, openNotes, pressShare],
  ["doc-settings", "doc-edited", ".publish-page", openNotes, pressShare, allSettings],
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
    const processes = []
    const processOf = (key) => {
      if (!processes.includes(key)) processes.push(key)
      return processes.indexOf(key)
    }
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
          audible: window.__coherenceLoud === true,
          snapshot:
            args.action.kind === "snapshot" ? (window.__coherencePicture ?? null) : null,
          memory: window.__coherencePicture
            ? { process: processOf(args.key), used: 2, room: 1 }
            : null,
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
  await page.locator(".settings-nav-item:not(.settings-result)", { hasText: tab }).click()
}

export {
  narrowCardFindings,
  readCardParts,
  selectionScreens,
  settleChat,
  turnOutcomesPage,
  awsSetupPage,
  openAwsSetup,
  seededSearch,
  costLimits,
  css,
  githubIssuesPreview,
  keys,
  names,
  selectorFor,
  sharesPreview,
  teamsPreview,
  openProviderReview,
  longChatSpec,
  TEAMS,
  teams,
  awsSetup,
  joinCardSources,
  SHARES,
  librarySources,
  FOLDER,
  libraryActions,
  MADE_UP_KEY,
  secretScreens,
  githubIssues,
  pullRequestCode,
  openGithubIssue,
  chatPlaceSources,
  linkedFolderSources,
  linkedFolder,
  linkedFolderScreens,
  chatPlace,
  handover,
  handedChat,
  handedInTheMenu,
  inTheProject,
  handoffsTab,
  handoverScreens,
  openPlaces,
  chatPlaceScreens,
  sharedProjectSources,
  ARTIFACTS,
  libraryTabSources,
  openIssuesLibrary,
  openLibraryTab,
  openArtifactChat,
  openDashboardChat,
  openInvestigationChat,
  artifactSources,
  liveDocumentSources,
  TOASTS,
  SSH_HOSTS,
  chatImageSources,
  sketchPicture,
  terminalSources,
  openTerminal,
  appPaneSources,
  openStudentApp,
  openAppPane,
  appPickSources,
  openAppPick,
  appHomeSources,
  appHome,
  appChatsSources,
  appChats,
  appNewTab,
  appOwnNewTab,
  appChatsTab,
  chatWithCompanions,
  companionBig,
  companionList,
  companionsListed,
  companionInAdvanced,
  companionSources,
  companionScreens,
  servicesScreens,
  keysScreens,
  toolsScreens,
  databaseScreens,
  requestsScreens,
  simulatorScreens,
  appChatsScreens,
  reloadedInTheme,
  advancedMode,
  projectSettings,
  issuesLayout,
  sharingSources,
  openTrip,
  openNotes,
  pressShare,
  allSettings,
  shareBox,
  sharingScreens,
  openLibrary,
  chooseIssuesLayout,
  openProjectNewTab,
  openProjectBrowser,
  dragBrowserBeside,
  answerBrowserPane,
  usageColumns,
  usageCounts,
  usageTable,
  usageTableFindings,
  openTeamsTab,
}

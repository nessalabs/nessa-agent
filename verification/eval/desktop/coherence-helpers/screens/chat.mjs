import {
  seededSearch,
  css,
  keys,
  selectorFor,
  teamsPreview,
  longChatSpec,
  teams,
  awsSetup,
  joinCardSources,
  libraryActions,
  githubIssues,
  pullRequestCode,
  openGithubIssue,
  handoverScreens,
  ARTIFACTS,
  openArtifactChat,
  openDashboardChat,
  openInvestigationChat,
  artifactSources,
  liveDocumentSources,
  chatImageSources,
  sketchPicture,
  terminalSources,
  openTerminal,
  companionScreens,
  servicesScreens,
  keysScreens,
  toolsScreens,
  databaseScreens,
  requestsScreens,
  simulatorScreens,
  reloadedInTheme,
  advancedMode,
} from "../shared.mjs"

const sideChatSources = [
  "src/desktop/workspace/ui/panes/side-chat.tsx",
  "src/desktop/workspace/ui/panes/side-chat.css",
]

const messageCardSources = [
  "src/conversation/ui/agent-view.",
  "src/conversation/ui/timer-card.",
  "src/desktop/workspace/ui/transcript/agent-views.",
]

async function openMessageCards(page) {
  await page.keyboard.press("ControlOrMeta+k")
  await page.locator(".workspace-switcher input").fill("Back up the NAS")
  await page.getByRole("option", { name: /Back up the NAS to B2/ }).click()
  await page.locator('[data-view-state="open"]').waitFor()
  await page.waitForTimeout(400)
}

const pageCardSources = [
  "src/conversation/ui/page-card.",
  "src/conversation/ui/use-live-page.",
  "src/conversation/ui/use-kept-pages.",
  "src/conversation/ui/view-actions.",
  "src/desktop/widgets/app/ui/agent-page",
]

async function openPageCards(page) {
  await page.keyboard.press("ControlOrMeta+k")
  await page.locator(".workspace-switcher input").fill("Move zsh")
  await page.getByRole("option", { name: /Move zsh config to XDG/ }).click()
  await page.locator('[data-page="closed"]').waitFor()
  await page.locator('[data-page="shown"] iframe').waitFor()
  await page.waitForTimeout(1200)
}

async function openTimers(page) {
  await page.keyboard.press("ControlOrMeta+k")
  await page.locator(".workspace-switcher input").fill("Essay: calm")
  await page.getByRole("option", { name: /Essay: calm software/ }).click()
  await page.locator('[data-timer="paused"]').waitFor()
  await page.waitForTimeout(400)
}

const workCardSources = [
  "src/desktop/workspace/ui/transcript/run-app.",
  "src/desktop/services/model/run-app.",
  "src/desktop/workspace/ui/transcript/work-card.",
  "src/desktop/workspace/ui/transcript/work-words.",
  "src/desktop/workspace/adapters/in-memory/sample-work.",
]

async function openWorkCard(page, title) {
  await page.getByText(title).first().click()
  await page.locator("[data-chat-work]").waitFor()
  await page.waitForTimeout(400)
}

async function openCombiningWork(page) {
  await openWorkCard(page, "Composer page mode threshold")
  await page.getByRole("button", { name: /^Merge into/ }).click()
  await page.locator("[data-chat-work-combining]").waitFor()
}

async function openUnsolvedWork(page) {
  await openCombiningWork(page)
  await page.locator('[data-chat-work-refused="unsolved"]').waitFor()
}

const turnSources = [
  "src/desktop/workspace/ui/transcript/turn-count.",
  "src/desktop/workspace/ui/chrome/changed-turns-source.",
  "src/desktop/workspace/ui/chat-views/turn-picker.",
  "src/desktop/workspace/ui/chat-views/also-changed.",
  "src/desktop/workspace/adapters/in-memory/sample-changes.",
]

const lights = "Titlebar traffic-light inset"

async function openEarlierTurn(page) {
  await openWorkCard(page, lights)
  await page.locator(".workspace-turn-count").waitFor()
}

async function openToolsOfEarlierTurn(page) {
  await openEarlierTurn(page)
  await page.locator('[data-slot="tool-trace-line"]').first().click()
  await page.waitForTimeout(400)
}

async function openTurnPicker(page) {
  await openEarlierTurn(page)
  await page.locator(".workspace-turn-count").click()
  await page.locator("[data-turn-picker]").click()
  await page.getByRole("menuitemradio", { name: /Does the toggle/ }).waitFor()
  await page.waitForTimeout(400)
}

async function openTurnWithoutChanges(page) {
  await openTurnPicker(page)
  await page.getByRole("menuitemradio", { name: /Does the toggle/ }).click()
  await page.getByText("No changes to show").waitFor()
  await page.waitForTimeout(400)
}

async function openOthersFiles(page) {
  await page.getByText("Frosted sidebar loses blur").first().click()
  await page.locator(".work-card [data-turn-changed]").click()
  await page.getByRole("button", { name: "Collapse all" }).click()
  await page.getByText("Also changed during this turn").waitFor()
  await page.waitForTimeout(400)
}

const setupCardSources = [
  "src/desktop/workspace/ui/transcript/setup-card.",
  "src/desktop/workspace/ui/transcript/setup-words.",
  "src/desktop/workspace/adapters/in-memory/sample-setup.",
]

async function openSetup(page, title) {
  await page.keyboard.press("ControlOrMeta+k")
  await page.locator(".workspace-switcher input").fill(title)
  await page.locator(".workspace-result").first().click()
  await page.mouse.move(0, 0)
  await page.locator("[data-chat-setup]").waitFor()
  await page.waitForTimeout(400)
}

async function openFailedSetup(page) {
  await openSetup(page, "Bump Tauri to 2.4")
  await page.getByRole("button", { name: "Show log" }).click()
  await page.mouse.move(0, 0)
}

async function openSideChat(page) {
  await page.getByRole("button", { name: "Pane actions" }).first().click()
  await page.getByRole("menuitem", { name: "Start side chat" }).click()
  await page
    .getByRole("region", { name: "Side chat" })
    .getByRole("textbox", { name: "Message" })
    .waitFor()
  await page.waitForTimeout(400)
}

async function selectReplyWords(page) {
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
}

async function speakInto(box) {
  await box.locator('[data-speak="idle"]').click()
  await box.locator('[data-speak="listening"]').waitFor()
  await box.page().waitForTimeout(1_200)
}

const boxScreen = (name, open, sources) => ({
  name: `speak-${name}`,
  page: "/desktop.html?says=Ask them why the totals moved last week.",
  ready: css.workspace,
  size: { width: 1440, height: 900 },
  open,
  sources: ["src/desktop/dictation/ui/", "src/dictation/ui/", ...sources],
})

async function openQuotePill(page) {
  await selectReplyWords(page)
  const pill = page.locator("[data-quote-selection]")
  await pill.getByRole("button", { name: "Comment", exact: true }).click()
  await pill.locator("[data-speak]").waitFor()
  await page.waitForTimeout(400)
  return pill
}

async function openQuoteCard(page) {
  const pill = await openQuotePill(page)
  await pill
    .getByRole("textbox", { name: "Comment on the selection" })
    .fill("Why this order?")
  await pill.getByRole("button", { name: "Add to message" }).click()
  await page.locator(".desktop-composer-quote .desktop-quote-chip").first().click()
  await page.waitForTimeout(400)
  return page.locator("[data-quote-card]")
}

async function openArtifactComments(page) {
  await openArtifactChat(page)
  await page.locator("[data-artifact-chip]").first().click()
  await page.locator(".nessa-document-content").first().waitFor()
  await page
    .locator("[data-artifact-view]")
    .getByRole("button", { name: "Comments", exact: true })
    .click()
  const thread = page.locator(".artifact-comments")
  await thread.waitFor()
  await page.waitForTimeout(600)
  return thread
}

async function openAgentsReply(page) {
  await page.locator(`${css.sidebar} .agents-overview-entry`).first().click()
  await page.locator("[data-overview-item]").first().click()
  await page.locator(css.peekConversation).waitFor()
  await page.waitForTimeout(400)
}

const dictationSources = [
  "src/desktop/fixture/dictation-preview.tsx",
  "dictation-preview.html",
  "src/desktop/dictation/ui/composer-dictation.ts",
  "src/dictation/ui/dictation-context.tsx",
  "src/desktop/ui/composer-dictation.tsx",
  "src/desktop/ui/composer-dictation.css",
  "src/dictation/ui/listening-bars.tsx",
  "src/dictation/ui/listening-bars.css",
]

const dictationScreen = (name, query, more = {}) => ({
  name: `dictation-${name}`,
  page: `/dictation-preview.html?${query}`,
  ready: ".desktop-composer",
  size: { width: 760, height: 480 },
  open: (page) =>
    page.waitForFunction(() =>
      document
        .getAnimations()
        .every(
          (animation) =>
            animation.playState === "finished" ||
            animation.effect?.getComputedTiming().iterations === Infinity,
        ),
    ),
  sources: dictationSources,
  ...more,
})

async function newestWordsShown(page) {
  return page.evaluate(() => {
    const end = document.querySelector(".desktop-composer-spoken-to")
    const box = document.querySelector(".desktop-composer-body")
    if (!end || !box) return ["the spoken words are not drawn"]
    const faded = end.closest(".desktop-home[data-page]") ? 32 : 0
    const clear = box.getBoundingClientRect().bottom - faded
    const below = end.getBoundingClientRect().bottom - clear
    return below > 0 ? [`the newest words end ${Math.round(below)}px too low`] : []
  })
}

async function cardsAboveTheComposer(page) {
  return page.evaluate(() => {
    const cards = document.querySelector("[data-toasts]")?.getBoundingClientRect()
    const dock = document.querySelector(".workspace-dock")?.getBoundingClientRect()
    if (!cards || !dock) return ["no card or no composer is drawn"]
    const gap = Math.round(dock.top - cards.bottom)
    return gap === 8 ? [] : [`the card ends ${gap}px above the composer, not 8px`]
  })
}

const failedToHear = (width, height) => ({
  name: `toast-above-the-composer-${width}`,
  page: "/desktop.html?deaf&says=",
  ready: css.workspace,
  size: { width, height },
  open: async (page) => {
    await page.locator(".workspace-dock .desktop-composer-microphone").first().click()
    await page.locator("[data-toast]").waitFor()
    await page.waitForTimeout(400)
  },
  check: cardsAboveTheComposer,
  sources: ["src/desktop/toasts/", "src/desktop/ui/clear-places.ts"],
})

export const screens = [
  failedToHear(1280, 800),
  failedToHear(800, 560),
  dictationScreen("idle", "phase=idle"),
  dictationScreen("asking", "phase=asking"),
  dictationScreen("getting-speech-ready", "phase=getting"),
  dictationScreen("elsewhere", "phase=elsewhere"),
  dictationScreen("nothing-heard", "phase=quiet"),
  dictationScreen("listening", "phase=listening"),
  dictationScreen("finishing", "phase=finishing"),
  dictationScreen("listening-narrow", "phase=listening", {
    size: { width: 380, height: 480 },
  }),
  dictationScreen("long", "phase=long", { check: newestWordsShown }),
  dictationScreen("new-chat", "phase=listening&place=home", {
    size: { width: 900, height: 720 },
  }),
  dictationScreen("new-chat-long", "phase=long&place=home", {
    size: { width: 900, height: 720 },
    check: newestWordsShown,
  }),
  dictationScreen("pill", "place=pill", {
    ready: ".call-pill",
    size: { width: 360, height: 90 },
    sources: ["src/desktop/voice/pill/"],
  }),
  boxScreen("quote-pill", openQuotePill, [
    "src/desktop/workspace/ui/transcript/quote-selection",
    "src/conversation/ui/quote-pill.css",
  ]),
  boxScreen(
    "quote-pill-listening",
    async (page) => speakInto(await openQuotePill(page)),
    [
      "src/desktop/workspace/ui/transcript/quote-selection",
      "src/conversation/ui/quote-pill.css",
    ],
  ),
  boxScreen("quote-card", openQuoteCard, ["src/desktop/ui/quote-card."]),
  boxScreen(
    "quote-card-listening",
    async (page) => speakInto(await openQuoteCard(page)),
    ["src/desktop/ui/quote-card."],
  ),
  boxScreen("artifact-comment", openArtifactComments, [
    "src/desktop/workspace/ui/artifacts/artifact-comments.",
  ]),
  boxScreen("agents-reply", openAgentsReply, [
    "src/desktop/workspace/ui/overview/reply-pill.",
  ]),
  {
    name: "message-cards",
    page: "/desktop.html",
    ready: css.workspace,
    scope: ".workspace-pane",
    size: { width: 1280, height: 900 },
    open: openMessageCards,
    sources: messageCardSources,
  },
  {
    name: "page-cards",
    page: "/desktop.html",
    ready: css.workspace,
    scope: ".workspace-pane",
    size: { width: 1280, height: 900 },
    open: openPageCards,
    sources: [...messageCardSources, ...pageCardSources],
  },
  {
    name: "timer-cards",
    page: "/desktop.html",
    ready: css.workspace,
    scope: ".workspace-pane",
    size: { width: 1280, height: 900 },
    open: openTimers,
    sources: [...messageCardSources, "src/conversation/model/view-timer.ts"],
  },
  {
    name: "message-cards-narrow",
    page: "/desktop.html",
    ready: css.workspace,
    scope: ".workspace-pane",
    size: { width: 420, height: 900 },
    open: async (page) => {
      await openMessageCards(page)
      await page.keyboard.press("Tab")
      await page.locator('[data-view-state="open"] button').last().focus()
    },
    sources: messageCardSources,
  },
  ...[1280, 850].flatMap((width) => [
    {
      name: `work-card-${width}`,
      page: "/desktop.html",
      ready: css.workspace,
      scope: ".workspace-pane",
      size: { width, height: 800 },
      open: (page) => openWorkCard(page, "Tint the window from a picture"),
      sources: workCardSources,
    },
    {
      name: `work-card-app-${width}`,
      page: "/desktop.html",
      ready: css.workspace,
      scope: ".workspace-pane",
      size: { width, height: 800 },
      open: async (page) => {
        await advancedMode(page)
        await openWorkCard(page, "Tint the window from a picture")
        await page.locator('[data-run-app="open"]').waitFor()
      },
      sources: workCardSources,
    },
    {
      name: `work-card-app-failed-${width}`,
      page: "/desktop.html",
      ready: css.workspace,
      scope: ".workspace-pane",
      size: { width, height: 800 },
      open: async (page) => {
        await advancedMode(page)
        await openWorkCard(page, "Composer page mode threshold")
        await page.getByRole("button", { name: "Run app" }).click()
        await page.getByRole("button", { name: "Fix app" }).waitFor()
      },
      sources: workCardSources,
    },
    {
      name: `work-card-still-open-${width}`,
      page: "/desktop.html",
      ready: css.workspace,
      scope: ".workspace-pane",
      size: { width, height: 800 },
      open: openUnsolvedWork,
      sources: workCardSources,
    },
    {
      name: `work-card-combining-${width}`,
      page: "/desktop.html",
      ready: css.workspace,
      scope: ".workspace-pane",
      size: { width, height: 800 },
      open: openCombiningWork,
      sources: workCardSources,
    },
  ]),
  ...[1440, 850].flatMap((width) =>
    [
      ["earlier", openEarlierTurn],
      ["tools", openToolsOfEarlierTurn],
      ["picker", openTurnPicker],
      ["none", openTurnWithoutChanges],
      ["others", openOthersFiles],
    ].map(([name, open]) => ({
      name: `turn-${name}-${width}`,
      page: "/desktop.html",
      ready: css.workspace,
      scope: name === "earlier" || name === "tools" ? ".workspace-pane" : undefined,
      size: { width, height: 800 },
      open,
      sources: turnSources,
    })),
  ),
  ...[1440, 820].flatMap((width) =>
    [
      ["asks", (page) => openSetup(page, "Night scene on 4K displays")],
      ["running", (page) => openSetup(page, "Frosted sidebar loses blur mid-slide")],
      ["failed", openFailedSetup],
    ].map(([name, open]) => ({
      name: `setup-${name}-${width}`,
      page: "/desktop.html",
      ready: css.workspace,
      size: { width, height: 800 },
      open,
      sources: setupCardSources,
    })),
  ),
  {
    name: "side-chat",
    page: "/desktop.html",
    ready: css.workspace,
    scope: ".workspace-pane",
    size: { width: 1280, height: 800 },
    open: openSideChat,
    sources: sideChatSources,
  },
  {
    name: "side-chat-narrow",
    page: "/desktop.html",
    ready: css.workspace,
    scope: ".workspace-pane",
    size: { width: 760, height: 800 },
    open: openSideChat,
    sources: sideChatSources,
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
  ...handoverScreens,
  ...companionScreens,
  ...servicesScreens,
  ...keysScreens,
  ...toolsScreens,
  ...databaseScreens,
  ...requestsScreens,
  ...simulatorScreens,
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
      await selectReplyWords(page)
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
  ...["toast", "devices"].map((shows) => ({
    name: `new-sign-in-${shows}`,
    page: "/desktop.html?cloud=new-sign-in",
    ready: "[data-toast] [data-mark='device']",
    size: { width: 1280, height: 900 },
    ...(shows === "devices" && {
      open: async (page) => {
        await page.getByRole("button", { name: "See devices" }).click()
        await page.locator('[data-cloud-devices="list"]').waitFor()
      },
    }),
    sources: ["src/desktop/cloud-devices/", "src/desktop/toasts/ui/"],
  })),
  ...["together", "outline", "away", "closed"].map((liveDoc) => ({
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
    name: "artifact-investigation",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openInvestigationChat(page)
      await page.waitForTimeout(600)
    },
    sources: [
      `${ARTIFACTS}investigation/`,
      `${ARTIFACTS}artifact-chip.tsx`,
      "src/desktop/workspace/model/investigation/",
    ],
  },
  {
    name: "artifact-investigation-evidence",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openInvestigationChat(page)
      await page.locator("[data-claim] button").first().click()
      await page.locator("[data-investigation] [data-looked-up]").first().waitFor()
      await page.locator("[data-claim]").first().scrollIntoViewIfNeeded()
      await page.waitForTimeout(600)
    },
    sources: [`${ARTIFACTS}investigation/`],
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
      await page.getByRole("menuitem", { name: "Show in outputs" }).click()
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
    name: "join-organization-dialog",
    page: "/desktop.html?workspace-preview=switcher",
    ready: "[data-workspace-switcher]",
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator("[data-workspace-switcher]").click()
      await page.locator('[data-workspace-action="join-organization"]').click()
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
      await page.locator("[data-workspace-switcher]").click()
      await page.locator('[data-workspace-action="join-organization"]').click()
      await page
        .locator("[data-organization-address]")
        .fill("https://acme.example.test/invite/abc")
      await page.locator('[data-organization-action="check"]').click()
      await page.locator('[data-organization-action="sign-in"]').waitFor()
    },
    sources: joinCardSources,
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
    sources: [
      "src/desktop/ui/menu/",
      "src/desktop/ui/composer-more.tsx",
      "src/desktop/ui/clears-composer.ts",
    ],
  },
  {
    name: "composer-below",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator(".desktop-composer-access").first().click()
      await page.locator('[role="menu"][data-state="open"]').waitFor()
    },
    sources: [
      "src/desktop/ui/composer-access-picker.tsx",
      "src/desktop/model/composer-layout.ts",
    ],
  },
  {
    name: "composer-place",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await advancedMode(page)
      await page.keyboard.press("ControlOrMeta+KeyN")
      const place = page.locator(".desktop-composer-base")
      await place.click()
      await page.getByRole("menuitemradio", { name: /^Own worktree/ }).click()
      await place.click()
      await page.getByRole("menuitem", { name: /^From / }).click()
      await page.getByRole("menuitemradio", { name: "release" }).waitFor()
    },
    sources: [
      "src/desktop/ui/composer-base-picker.tsx",
      "src/desktop/workspace/ui/panes/composer-base.ts",
    ],
  },
  {
    name: "composer-place-narrow",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 850, height: 900 },
    open: async (page) => {
      await advancedMode(page)
      await page.keyboard.press("ControlOrMeta+KeyN")
      const place = page.locator(".desktop-composer-base")
      await place.click()
      await page.getByRole("menuitemradio", { name: /^Own worktree/ }).click()
      await place.click()
      await page.getByRole("menuitem", { name: /^From / }).click()
      await page.getByRole("menuitemradio", { name: "release" }).waitFor()
    },
    sources: [
      "src/desktop/ui/composer-base-picker.tsx",
      "src/desktop/workspace/ui/panes/composer-base.ts",
    ],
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
    size: { width: 440, height: 1230 },
    sources: [
      "grant-preview.html",
      "grant.html",
      "src/desktop/fixture/grant-preview.tsx",
      "src/desktop/permissions/ui/allow-access.tsx",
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
  ...[
    ["command", null],
    ["push", "Details"],
    ["several", "More choices"],
    ["app", "More choices"],
    ["full", null],
  ].map(([kind, open]) => ({
    name: `panel-question-${kind}`,
    page: `/tray-preview.html?permission=${kind}`,
    ready: ".question-dock",
    size: { width: 420, height: 760 },
    open: async (page) => {
      if (open) await page.getByRole("button", { name: open }).click()
      await page.locator(".question-dock-deny[aria-disabled=false]").waitFor()
    },
    sources: [
      "tray-preview.html",
      "src/panel/fixture/tray-preview.tsx",
      "src/panel/fixture/permission-preview.tsx",
      "src/panel/fixture/permission-samples.ts",
      "src/panel/ui/access-ask.tsx",
      "src/panel/ui/composer-model-picker.tsx",
      "src/conversation/ui/question-dock.tsx",
      "src/conversation/ui/question-dock.css",
      "src/conversation/ui/permission-question.tsx",
      "src/conversation/ui/access-question.tsx",
    ],
  })),
  ...["one", "three", "many", "long", "loading", "failed"].map((kind) => ({
    name: `panel-ask-${kind}`,
    page: `/tray-preview.html?question=${kind}`,
    ready: ".question-dock",
    size: { width: 420, height: 760 },
    open: async (page) => {
      if (kind !== "loading" && kind !== "failed")
        await page.locator(".ask-card-option[aria-disabled=false]").first().waitFor()
    },
    sources: [
      "tray-preview.html",
      "src/panel/fixture/tray-preview.tsx",
      "src/panel/fixture/question-preview.tsx",
      "src/panel/fixture/question-samples.ts",
      "src/conversation/ui/question-dock.tsx",
      "src/conversation/ui/question-dock.css",
      "src/conversation/ui/ask-card.tsx",
      "src/conversation/ui/ask-card.css",
    ],
  })),
  ...[
    ["many", 420],
    ["two", 420],
    ["queued", 420],
    ["many", 340],
  ].flatMap(([open, width]) =>
    [false, true].map((pressed) => ({
      name: `panel-open-cards-${open}${width === 420 ? "" : "-narrow"}${pressed ? "-pressed" : ""}`,
      page: `/tray-preview.html?quiet&open=${open}`,
      ready: "[data-pill]",
      size: { width, height: 760 },
      open: async (page) => {
        if (pressed) await page.locator("[data-pill]").first().click()
        await page.waitForTimeout(600)
      },
      sources: [
        "src/panel/fixture/open-cards-preview.tsx",
        "src/conversation/ui/open-cards.",
        "src/conversation/ui/use-views-in-sight.ts",
        "src/conversation/model/open-views.ts",
      ],
    })),
  ),
  {
    name: "panel-open-cards-many-list",
    page: "/tray-preview.html?quiet&open=many",
    ready: "[data-pill]",
    size: { width: 420, height: 760 },
    open: async (page) => {
      await page.locator("[data-pill]").last().click()
      await page.waitForTimeout(600)
    },
    sources: [
      "src/panel/fixture/open-cards-preview.tsx",
      "src/conversation/ui/open-cards.",
    ],
  },
  {
    name: "panel-ask-three-linux",
    page: "/tray-preview.html?question=three&layout",
    ready: ".question-dock",
    size: { width: 420, height: 760 },
    open: async (page) => {
      await page.locator(".ask-card-option[aria-disabled=false]").first().waitFor()
      await page.waitForFunction(() => {
        const top = (selector) =>
          document.querySelector(selector)?.getBoundingClientRect().top ?? Number.NaN
        const above = top(".ask-card") - top('.ask-deck-behind[data-depth="1"]')
        return above > 0 && above < 24
      })
    },
    sources: [
      "tray-preview.html",
      "src/panel/fixture/tray-preview.tsx",
      "src/panel/fixture/question-preview.tsx",
      "src/conversation/ui/ask-card.tsx",
      "src/conversation/ui/ask-card.css",
      "src/styles.css",
    ],
  },
  {
    name: "panel-long-message-linux",
    page: "/tray-preview.html?layout",
    ready: '[aria-label="Message"]',
    size: { width: 420, height: 760 },
    open: async (page) => {
      await page.locator('[aria-label="Message"]').last().click()
      await page.keyboard.type(
        "Look at the failed payments of last week and tell me which ones we should try again first.",
      )
      await page.locator('[data-slot="pill-composer"][data-multiline]').waitFor()
      await page.waitForFunction(() => {
        const row = document.querySelector('[data-slot="pill-composer-row"]')
        return row !== null && Number.parseFloat(getComputedStyle(row).paddingLeft) >= 6
      })
    },
    sources: [
      "tray-preview.html",
      "src/panel/fixture/tray-preview.tsx",
      "src/styles.css",
    ],
  },
  {
    name: "panel-permission-command-linux",
    page: "/tray-preview.html?permission=command&layout",
    ready: ".question-dock",
    size: { width: 420, height: 760 },
    open: async (page) => {
      await page.waitForFunction(() => {
        const box = document
          .querySelector(".question-dock")
          ?.closest('[data-slot="pill-composer"]')
          ?.getBoundingClientRect()
        return (box?.height ?? 0) > 0
      })
    },
    sources: [
      "tray-preview.html",
      "src/panel/fixture/tray-preview.tsx",
      "src/panel/fixture/permission-preview.tsx",
      "src/conversation/ui/question-dock.css",
      "src/styles.css",
    ],
  },
  ...["one", "three", "many", "long", "decision"].map((kind) => ({
    name: `panel-answered-${kind}`,
    page: `/tray-preview.html?answered=${kind}`,
    ready: kind === "decision" ? "[data-message-answer]" : "[data-answered-question]",
    size: { width: 420, height: 760 },
    sources: [
      "tray-preview.html",
      "src/panel/fixture/tray-preview.tsx",
      "src/panel/fixture/answered-preview.tsx",
      "src/panel/fixture/question-samples.ts",
      "src/conversation/ui/answered-card.tsx",
      "src/conversation/ui/answered-card.css",
      "src/conversation/model/answered-ask.ts",
    ],
  })),
  ...["short", "long", "two"].map((kind) => ({
    name: `panel-missed-${kind}`,
    page: `/tray-preview.html?missed=${kind}`,
    ready: "[data-skipped-question] button",
    size: { width: 420, height: 760 },
    sources: [
      "tray-preview.html",
      "src/panel/fixture/tray-preview.tsx",
      "src/panel/fixture/missed-preview.tsx",
      "src/conversation/ui/skipped-question.tsx",
      "src/conversation/model/skipped-ask.ts",
    ],
  })),
  ...[
    ["picked", "[data-pending-model-switch]"],
    ["waiting", "[data-message-waiting] button"],
    ["switching", "[data-message-waiting]"],
    ["refused", "[data-send-failure]"],
  ].map(([state, ready]) => ({
    name: `panel-model-${state}`,
    page: `/tray-preview.html?model=${state}`,
    ready,
    size: { width: 420, height: 760 },
    sources: [
      "src/panel/fixture/model-switch-preview.tsx",
      "src/conversation/ui/pending-model-switch.tsx",
      "src/conversation/ui/transcript.tsx",
      "src/conversation/ui/conversation-notification.tsx",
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
    "helper-settings",
    "helper-project",
    "helper-rules",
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
      "src/desktop/workspace/ui/decisions/decisions-helper-settings.tsx",
      "src/desktop/workspace/ui/decisions/project-filter.tsx",
      "src/desktop/workspace/ui/decisions/project-rules.tsx",
      "src/desktop/workspace/ui/decisions/decision-pill.tsx",
      "src/desktop/workspace/ui/decisions/decision-doc.tsx",
      "src/desktop/workspace/ui/decisions/folder-answer.tsx",
      "src/desktop/workspace/ui/decisions/decision-ports.tsx",
      "src/desktop/workspace/ui/decisions/show-anyway.tsx",
    ],
  })),
  ...["held", "open", "sent"].map((state) => ({
    name: `panel-quotes-${state}`,
    page: `/tray-preview.html?quotes=${state}`,
    ready: "[data-quotes]",
    size: { width: 420, height: 760 },
    open: (page) => page.waitForTimeout(600),
    sources: [
      "src/panel/fixture/quotes-preview.tsx",
      "src/panel/ui/quote-tile.tsx",
      "src/panel/ui/quote-sheet.tsx",
      "src/conversation/ui/message-content.tsx",
    ],
  })),
  ...["reply", "written", "listening", "failed", "deaf"].map((state) => ({
    name: `panel-reply-${state}`,
    page: `/tray-preview.html?quotes=${state}`,
    ready: "[data-quotes]",
    size: { width: 420, height: 760 },
    open: async (page) => {
      if (state === "failed") await page.route("**/reply-pill*", (route) => route.abort())
      const words = page
        .locator("[data-quotes] p")
        .filter({ hasText: "resets on restart" })
      await words.first().click({ clickCount: 3 })
      if (state === "failed") {
        await page.locator("[data-quote-failed]").waitFor()
        return
      }
      const pill = page.locator(".nessa-quote-pill")
      await pill.waitFor()
      if (state === "written") await pill.getByRole("textbox").fill("Is that safe?")
      if (state === "listening") await pill.locator(".nessa-speak").click()
      await page.waitForTimeout(400)
    },
    sources: [
      "src/panel/fixture/quotes-preview.tsx",
      "src/panel/ui/speech-notice.tsx",
      "src/panel/ui/composer-notices.tsx",
      "src/conversation/ui/reply-pill.tsx",
      "src/conversation/ui/quote-selection.tsx",
      "src/conversation/ui/quote-pill-boundary.tsx",
      "src/conversation/ui/quote-pill.css",
      "src/dictation/ui/speak-button.",
    ],
  })),
  ...["shown", "waiting", "failed"].map((state) => ({
    name: `panel-drawing-${state}`,
    page: "/tray-preview.html?drawing",
    ready: "[data-slot='chat-bubble']",
    size: { width: 420, height: 520 },
    open: async (page) => {
      if (state === "waiting") await page.route("**/screen-picture.*", () => {})
      if (state === "failed")
        await page.route("**/screen-picture.*", (route) => route.abort())
      if (state !== "shown") await reloadedInTheme(page, "main")
      const part = {
        shown: "figure svg",
        waiting: ".aspect-video",
        failed: "[role=alert]",
      }
      await page.locator(`[data-slot='chat-bubble'] ${part[state]}`).waitFor()
      await page.waitForTimeout(400)
    },
    sources: [
      "src/panel/fixture/drawing-preview.tsx",
      "src/panel/fixture/chat-preview.tsx",
      "src/conversation/ui/written-screen.tsx",
      "src/conversation/ui/screen-picture.tsx",
      "src/conversation/ui/shown-boundary.tsx",
    ],
  })),
  {
    name: "panel-weather-failed",
    page: "/tray-preview.html?weather=landed",
    ready: "[data-slot='chat-bubble']",
    size: { width: 420, height: 520 },
    open: async (page) => {
      await page.route("**/fact-card.*", (route) => route.abort())
      await reloadedInTheme(page, "main")
      await page.locator("[role=alert]").first().waitFor()
      await page.waitForTimeout(400)
    },
    sources: [
      "src/conversation/ui/fact-card.tsx",
      "src/conversation/ui/late-part.tsx",
      "src/conversation/ui/shown-boundary.tsx",
    ],
  },
  {
    name: "panel-work-list",
    page: "/tray-preview.html?work",
    ready: "[data-slot='chat-bubble']",
    size: { width: 420, height: 760 },
    open: async (page) => {
      await page.getByRole("button", { name: /^Ran/ }).click()
      await page.getByText("Checked browser availability").waitFor()
    },
    sources: [
      "src/panel/fixture/work-preview.tsx",
      "src/conversation/ui/work-",
      "src/conversation/model/answer-markers.ts",
      "src/conversation/model/tool-input.ts",
    ],
  },
  ...["number", "alone", "longest"].map((state) => ({
    name: `panel-number-${state}`,
    page: `/tray-preview.html?plan=${state}`,
    ready: state === "alone" ? "[data-view]" : "[data-plan]",
    size: { width: 420, height: 760 },
    open: async (page) => {
      if (state === "alone") return
      await page.locator("[data-finish]").click()
      await page.locator('[data-plan-state="answered"]').waitFor()
      await page.waitForTimeout(500)
    },
    sources: [
      "src/panel/fixture/plan-preview.tsx",
      "src/panel/fixture/chat-preview.tsx",
      "src/conversation/ui/number-card.",
      "src/conversation/ui/plan-card.",
    ],
  })),
  ...["running", "done", "failed", "long"].map((state) => ({
    name: `panel-plan-${state}`,
    page: `/tray-preview.html?plan=${state}`,
    ready: "[data-plan]",
    size: { width: 420, height: 760 },
    sources: [
      "src/panel/fixture/plan-preview.tsx",
      "src/panel/fixture/chat-preview.tsx",
      "src/conversation/ui/plan-card.",
      "src/conversation/model/agent-plan.ts",
    ],
  })),
  ...[
    "written",
    "answered",
    "typed",
    "known",
    "stranger",
    "shared",
    "refused",
    "unknown",
    "sent",
  ].map((state) => ({
    name: `panel-message-${state}`,
    page: `/tray-preview.html?message=${state === "typed" ? "written" : state}`,
    ready: "[data-view]",
    size: { width: 420, height: 520 },
    ...(state === "typed"
      ? {
          open: (page) =>
            page.locator("[data-view] textarea").fill("Ten minutes late, sorry!"),
        }
      : {}),
    ...(["refused", "unknown"].includes(state)
      ? {
          open: async (page) => {
            await page.getByRole("button", { name: "Send", exact: true }).click()
            await page.locator("[data-view] [role=status]").waitFor()
          },
        }
      : {}),
    sources: [
      "src/panel/fixture/message-preview.tsx",
      "src/panel/fixture/chat-preview.tsx",
      "src/conversation/ui/agent-view.",
      "src/conversation/ui/message-edits.ts",
      "src/conversation/model/message-edit.ts",
      "src/conversation/model/recipient.ts",
      "src/conversation/ui/use-recipient.tsx",
      "src/composition/browser.tsx",
      "src/conversation/model/sending.ts",
      "src/conversation/ui/use-sending.ts",
      "src/conversation/ui/view-actions.tsx",
    ],
  })),
  ...[
    "running",
    "running-long",
    "hours",
    "hours-long",
    "day",
    "day-long",
    "paused",
    "rang",
    "rang-long",
    "over",
    "cancelled",
    "cancelled-long",
  ].map((state) => ({
    name: `panel-timer-${state}`,
    page: `/tray-preview.html?timer=${state}`,
    ready: "[data-timer]",
    size: { width: 420, height: 520 },
    sources: [
      "src/panel/fixture/timer-preview.tsx",
      "src/panel/fixture/chat-preview.tsx",
      "src/conversation/ui/timer-card.",
      "src/conversation/model/view-timer.ts",
    ],
  })),
  ...[
    "running",
    "running-long",
    "running-many",
    "passed",
    "failed",
    "none",
    "merged",
    "signed-out",
    "not-theirs",
    "ended",
    "loading",
  ].map((state) => ({
    name: `panel-checks-${state}`,
    page: `/tray-preview.html?checks=${state}`,
    ready: "[data-view]",
    size: { width: 420, height: 520 },
    sources: [
      "src/panel/fixture/checks-preview.tsx",
      "src/panel/fixture/chat-preview.tsx",
      "src/conversation/ui/pull-checks-card.",
      "src/conversation/model/pull-checks.ts",
    ],
  })),
  ...[
    "rain",
    "dry",
    "cloudy",
    "snow",
    "long",
    "over",
    "tomorrow",
    "waiting",
    "air",
    "delayed",
    "flight-long",
    "due",
    "landed",
    "cancelled",
  ].map((state) => ({
    name: `panel-weather-${state}`,
    page: `/tray-preview.html?weather=${state}`,
    ready: "[data-view]",
    size: { width: 420, height: 520 },
    sources: [
      "src/panel/fixture/weather-preview.tsx",
      "src/panel/fixture/chat-preview.tsx",
      "src/conversation/ui/weather-",
      "src/conversation/ui/flight-card.",
      "src/conversation/ui/moving-picture.",
      "src/conversation/ui/pictures.ts",
      "src/conversation/model/weather.ts",
      "src/conversation/model/flight.ts",
    ],
  })),
  ...["shown", "stopped", "refused", "long", "not-closed", "resting"].map((state) => ({
    name: `panel-kept-page-${state}`,
    page: `/tray-preview.html?kept=${state}`,
    ready:
      state === "resting"
        ? "[data-kept-page] [role=tab]"
        : "[data-kept-page] [data-page]",
    size: { width: 420, height: 760 },
    sources: [
      "src/panel/fixture/kept-page-preview.tsx",
      "src/panel/fixture/page-preview.tsx",
      "src/panel/ui/kept-page-tab.",
      "src/conversation/ui/kept-page.",
      ...pageCardSources,
    ],
  })),
  ...["shown", "long", "kept", "full", "stopped", "refused", "took-keys", "answered"].map(
    (state) => ({
      name: `panel-page-${state}`,
      page: `/tray-preview.html?page=${state}`,
      ready: "[data-view]",
      size: { width: 420, height: 520 },
      sources: [
        "src/panel/fixture/page-preview.tsx",
        "src/panel/fixture/chat-preview.tsx",
        ...pageCardSources,
      ],
    }),
  ),
  ...["waiting", "sending", "failed", "screening"].map((state) => ({
    name: `panel-decision-${state}`,
    page: `/tray-preview.html?ask=${state}`,
    ready: state === "screening" ? "[data-owner-ask]" : ".ask-card",
    size: { width: 420, height: 760 },
    open: async (page) => {
      if (state !== "sending" && state !== "failed") return
      await page.locator(".ask-card-option[aria-disabled=false]").first().click()
      if (state === "failed") await page.locator(".ask-card-failure").waitFor()
    },
    sources: [
      "src/panel/fixture/tray-preview.",
      "src/panel/ui/owner-ask.tsx",
      "src/panel/fixture/decision-preview.tsx",
      "src/conversation/ui/owner-ask-screening.",
      "src/conversation/ui/ask-card.",
    ],
  })),
  ...["page", "modal"].map((place) => ({
    name: `decisions-${place}`,
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      if (place === "modal") {
        await page
          .locator(css.sidebar)
          .getByRole("button", { name: /^release(?!\s+settings\b)/i })
          .first()
          .click()
        await page.locator(selectorFor.sessionListRowFor("tauri-bump")).click()
        await page.locator("[data-owner-ask-decide]").first().click()
      } else {
        await page
          .locator('.decisions-entry, button.issues-side-row[aria-label^="Decisions"]')
          .first()
          .click()
      }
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
  pullRequestCode("diff", 1280, (page) =>
    page.locator("[data-slot=diff-file] [data-column-number]").first().waitFor(),
  ),
  pullRequestCode("overview", 1280, async (page) => {
    await page.getByRole("button", { name: "Overview", exact: true }).click()
    await page.getByText("Changed files", { exact: true }).last().waitFor()
  }),
  pullRequestCode("small-window", 960, (page) =>
    page.locator("[data-slot=diff-file] [data-column-number]").first().waitFor(),
  ),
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
      "src/desktop/settings/enterprise/fixture/preview.states.tsx",
      "src/desktop/settings/enterprise/ui/enterprise.css",
      "src/desktop/settings/enterprise/fixture/preview.tsx",
      "src/desktop/settings/enterprise/fixture/states.ts",
      "src/desktop/teams/ui/read-failure.tsx",
      "src/desktop/settings/enterprise/model/enterprise-page.ts",
    ],
  })),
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
      await page.getByRole("menuitem", { name: "Leave company…" }).click()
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
    "offered",
    "listed",
    "not-serving",
    "profiles",
    "create",
    "company",
    "confirm",
    "update",
    "review-update",
    "working",
    "undone",
    "verifying",
    "stopped",
    "ready",
  ].map(awsSetup),
]

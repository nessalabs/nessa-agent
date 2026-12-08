import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { appFrame } from "../lib/apps.mjs"
import { css, keys, selectorFor } from "../lib/selectors.mjs"
import { flatSurfaceFailures } from "../lib/workspace.mjs"
import { noteLiveMountResourceAbort } from "../lib/browser.mjs"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import { randomUUID } from "node:crypto"
import { setTimeout as sleep } from "node:timers/promises"
import { waitFor } from "../lib/gateway-stack.mjs"
import { prompt, send, settled, titleOf, windowRead } from "../lib/stress-shared.mjs"
import {
  chatTabs,
  noHistoryButtons,
  sidebarParks,
} from "../lib/stress-shared/desktop.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "windows",
  default: 1,
  what: "turns where an agent reads the window: beside another pane, the focused chat's panel (two tabs, the front tab, hidden and shown, then the other chat), then alone; the sidebar it folds parks once its slide ends and is reachable again when opened",
  shuffled: 260,
}

/**
 * window: the sidebar is hidden with ⌘B, another conversation is
 * opened beside the main one with ⌘-click and asks the agent
 * what the window shows: it is the focused pane on the right,
 * the main conversation on the left, the sidebar closed; the
 * focused chat then opens two panel widgets (the talk board and
 * a pin from another server), the front tab is the other one,
 * ⌥⌘B hides and shows the panel, and focusing the main chat
 * reads that chat's empty panel rather than the one beside;
 * the pane beside is closed with ⌘W and the sidebar shown
 * again, and the main conversation, asked in its composer, is
 * the whole window;
 * beside, the panes are regions of one flat chat surface that
 * reaches the window's top, right and bottom edges: no pane
 * draws a fill or rim of its own, and a hairline down the
 * middle of the gutter between them divides them; no tab
 * strip is drawn for the chats, each pane has one header in
 * the titlebar's row, clear of the window's controls, and its
 * picture runs up to the window's top edge — with the session
 * list shown and with the panes alone; with the list hidden,
 * choosing the channel in the sidebar shows it again
 */
export default async function windowStep(run, step, failures) {
  const conversationId = randomUUID()
  const first = prompt(run, STRESS.reply, step, " beside")
  await run.client.conversation.create({ conversationId, agent: run.stack.agent })
  run.checked.push(conversationId)
  await run.client.conversation.submit(
    run.client.conversation.prepare(conversationId, first),
  )
  await settled(run, conversationId, new Set(), first, "completed", failures)
  if (failures.length) return
  // ⌘B hides the sidebar, which makes room for a pane beside; ⌘-click on a
  // row in the session list then opens it there, focused. The page is a Mac's.
  const folded = await lookHolds(run.page, "folding the sidebar")
  await run.page.keyboard.press(keys.toggleSidebar)
  await sidebarParks(run.page, failures, false)
  await folded(failures)
  await run.page
    .locator(selectorFor.sessionListRowFor(conversationId), {
      hasText: await titleOf(run, conversationId),
    })
    .click({
      modifiers: ["Meta"],
      timeout: 15_000,
    })
  if (
    !(await waitFor(async () => (await run.page.locator(css.pane).count()) === 2, 10_000))
  ) {
    failures.push(
      `opening beside left ${await run.page.locator(css.pane).count()} panes, not 2`,
    )
    return
  }
  await flatPanes(run.page, failures)
  // Asked in the composer of the pane beside, the focused one.
  const beside = await windowRead(
    run,
    conversationId,
    step,
    " beside",
    failures,
    (said) =>
      said.you?.position === "right" &&
      said.you.focused === true &&
      said.windows?.length === 1 &&
      said.windows[0].sidebar === "closed" &&
      said.windows[0].sessionList === "open" &&
      said.windows[0].panes.some(
        (pane) =>
          pane.threadId === run.main.id &&
          pane.position === "left" &&
          pane.focused === false,
      ),
  )
  if (beside) {
    const window = beside.windows[0]
    if (window.arrangement !== "columns" || window.showing !== "panes")
      failures.push(`the window reads as ${window.arrangement} showing ${window.showing}`)
    const left = window.panes.find((pane) => pane.threadId === run.main.id)
    if (left?.you !== false || left?.available === false || left?.kind !== "conversation")
      failures.push(`the main conversation's pane reads ${JSON.stringify(left)}`)
  }
  if (failures.length) return
  // The focused chat's panel: two tabs, the front one, hidden and shown,
  // then the other chat. read_window is what the agent is told.
  await focusedChatPanel(run, conversationId, step, failures)
  if (failures.length) return
  // One header per chat, in the titlebar's row — beside the session list,
  // and with the panes alone at the window's edge.
  await headersLand(run.page, "beside the session list", failures)
  await run.page.keyboard.press(keys.toggleSessionList)
  await waitFor(
    async () =>
      (await run.page.locator(`${css.workspace}[data-panes-alone]`).count()) === 1,
    5_000,
  )
  await headersLand(run.page, "with the panes alone", failures)
  await run.page.keyboard.press(keys.toggleSessionList)
  await waitFor(
    async () =>
      (await run.page.locator(`${css.workspace}[data-panes-alone]`).count()) === 0,
    5_000,
  )
  if (failures.length) return
  // ⌘W closes the focused pane: the one beside.
  const closed = await lookHolds(run.page, "closing the pane beside")
  await run.page.keyboard.press(keys.closePane)
  if (
    !(await waitFor(async () => (await run.page.locator(css.pane).count()) === 1, 10_000))
  ) {
    failures.push("⌘W did not close the pane beside")
    return
  }
  await closed(failures)
  // A new session beside names itself: alone, a home is its greeting;
  // beside another pane every pane says what it is (UI audit #27).
  await homeBesideNamed(run.page, failures)
  await noHistoryButtons(run.page, failures, "the window")
  if (failures.length) return
  const unfolded = await lookHolds(run.page, "opening the sidebar")
  await run.page.keyboard.press(keys.toggleSidebar)
  await sidebarParks(run.page, failures, true)
  await unfolded(failures)
  await channelShowsList(run.page, failures)
  if (failures.length) return
  // Conversations opens at its coordinator, so the main chat is opened
  // again, by its id: the row beside it quotes the window, the main
  // conversation's title with it. Asked from the main conversation's
  // composer: it is the whole window now, the session list shown again by
  // the channel.
  await openStressConversation(run.page, run.main.id, run.main.title)
  await windowRead(
    run,
    run.main.id,
    step,
    " alone",
    failures,
    (said) =>
      said.you?.position === "full" &&
      said.you.focused === true &&
      said.windows?.length === 1 &&
      said.windows[0].sessionList === "open" &&
      said.windows[0].panes.length === 1,
  )
}

/**
 * The folded sidebar parks once its slide has ended (#1177): hidden from
 * assistive tech from the fold, then inert, unpainted and skipped by style
 * (`content-visibility: hidden`) in one change, so its rows are never
 * restyled on a frame of the fold. Opened again, it is reachable at once.
 */
/**
 * Watches every frame of a fold, a split or a close for a pane that changes
 * how it looks while it moves: a composer losing its glass blur or shadow, or
 * a laid-out scene skipped for a frame. Either flashed on every fold and drop
 * and read as the window flickering. Call it before the key, and the function
 * it returns after the motion has landed.
 */
async function lookHolds(page, label) {
  await page.evaluate(() => {
    const seen = []
    let on = true
    const tick = () => {
      if (!on) return
      for (const composer of document.querySelectorAll(".desktop-composer")) {
        const style = getComputedStyle(composer)
        if (style.backdropFilter === "none" || style.boxShadow === "none")
          seen.push(`composer ${style.backdropFilter} / ${style.boxShadow}`)
      }
      for (const scene of document.querySelectorAll(
        ".desktop-night-scene[data-scene-complete]",
      ))
        if (getComputedStyle(scene).contentVisibility === "hidden")
          seen.push("a laid-out scene skipped")
      requestAnimationFrame(tick)
    }
    requestAnimationFrame(tick)
    window.__stressLook = () => {
      on = false
      return seen
    }
  })
  return async (failures) => {
    await page.waitForTimeout(700)
    const seen = await page.evaluate(() => window.__stressLook?.() ?? [])
    if (seen.length)
      failures.push(
        `${label}: a pane changed its look while it moved, in ${seen.length} frame(s), e.g. ${seen[0]}`,
      )
  }
}

/**
 * Choosing a channel shows its sessions: with the session list hidden, a
 * click on the main conversation's channel in the sidebar shows the list
 * again and leaves the one pane as it was. The person can hide it again.
 */
async function channelShowsList(page, failures) {
  const list = (state) => page.locator(`${css.workspace}[data-list="${state}"]`)
  await page.keyboard.press(keys.toggleSessionList)
  if (!(await waitFor(async () => (await list("closed").count()) === 1, 5_000))) {
    failures.push("the session list did not hide")
    return
  }
  await page
    .locator(`${css.sidebar} nav`)
    .getByText("Conversations", { exact: true })
    .first()
    .click({ timeout: 10_000 })
  if (!(await waitFor(async () => (await list("open").count()) === 1, 5_000)))
    failures.push("choosing a channel left the session list hidden")
  const panes = await page.locator(css.pane).count()
  if (panes !== 1) failures.push(`choosing a channel left ${panes} panes, not 1`)
}

/**
 * The focused chat's right panel, as `read_window` must say it: two widgets
 * opened there, the other tab brought to the front, the panel hidden and
 * shown, then the other chat focused. `conversationId` is the chat in front
 * when this starts, and it is again when this returns.
 */
async function focusedChatPanel(run, conversationId, step, failures) {
  const page = run.page
  const text = prompt(run, STRESS.panelTabs, step)
  const seen = await send(
    run,
    conversationId,
    text,
    failures,
    undefined,
    page.locator(css.focusedPane).locator(css.conversationDock),
  )
  const { turn } = await settled(run, conversationId, seen, text, "completed", failures)
  if (!turn) return
  const talk = await inlineApp(page, '[data-talk="panel"]')
  const pin = await inlineApp(page, '[data-pin="panel"]')
  if (!talk || !pin) {
    failures.push(
      `the focused chat drew ${talk ? "" : "no talk board"}${talk || pin ? "" : " and "}${pin ? "" : "no panel pin"}`,
    )
    return
  }
  await talk.waitForSelector('body[data-talk-state="live"]', { timeout: 20_000 })
  // The button is in the app's frame. Activating it is the click the person
  // makes; a pointer click from the page does not reach it once two apps
  // share the pane.
  await talk.evaluate(() => document.querySelector('[data-talk="panel"]').click())
  const tabs = () => page.locator(`${css.chatPanelTabs} [role="tab"]`)
  if (!(await waitFor(async () => (await tabs().count()) === 1, 10_000))) {
    failures.push("the talk board did not open a panel tab")
    return
  }
  // The front tab is the only panel frame. Opening the pin replaces it, and
  // a sandbox document still loading is aborted (proxy.html, net::ERR_ABORTED).
  if (!(await panelAppReady(page, 'body[data-talk-state="live"]'))) {
    failures.push(
      "the talk board's panel frame was still loading when the next tab opened",
    )
    return
  }
  await pin.waitForSelector('body[data-pin-state="live"]', { timeout: 20_000 })
  await pin.evaluate(() => document.querySelector('[data-pin="panel"]').click())
  if (!(await waitFor(async () => (await tabs().count()) === 2, 10_000))) {
    failures.push("the pin did not open a second panel tab")
    return
  }
  // Opening a tab replaces the inline frame. Its resource fetch abort is the
  // one the mount already took, the same as the huddle step.
  noteLiveMountResourceAbort(run.opened, "live", run.stack.gateway.url)
  const plugins = ["mcp:mcptest", "mcp:panelpin"]
  const owned = (panel) =>
    panel?.tabs?.length === 2 &&
    panel.tabs.every((tab) => tabIdBelongs(tab, conversationId)) &&
    plugins.every((plugin) => panel.tabs.some((tab) => tab.plugin === plugin))
  const opened = await windowRead(
    run,
    conversationId,
    step,
    " panel open",
    failures,
    (said) => {
      const panel = said.windows?.[0]?.panel
      return (
        panel?.open === "open" && owned(panel) && panel.front?.plugin === "mcp:panelpin"
      )
    },
  )
  if (!opened) return
  const openPanel = opened.windows[0].panel
  if (!(await panelAppReady(page, 'body[data-pin-state="live"]'))) {
    failures.push("the pin's panel frame was still loading when its tab left the front")
    return
  }
  const other = page.locator(`${css.chatPanelTabs} [role="tab"][aria-selected="false"]`)
  await other.click()
  if (!(await panelAppReady(page, 'body[data-talk-state="live"]'))) {
    failures.push("the talk board's panel frame was still loading when the chat changed")
    return
  }
  const front = await windowRead(
    run,
    conversationId,
    step,
    " panel front",
    failures,
    (said) => {
      const panel = said.windows?.[0]?.panel
      return (
        panel?.open === "open" &&
        samePanelTabs(panel, openPanel) &&
        panel.front?.plugin === "mcp:mcptest" &&
        panel.front?.id !== openPanel.front.id
      )
    },
  )
  if (!front) return
  const shown = front.windows[0].panel
  await page.keyboard.press("Meta+Alt+KeyB")
  if (
    !(await waitFor(
      async () =>
        (await page.locator("#workspace-panel").getAttribute("aria-hidden")) === "true",
      3_000,
    ))
  ) {
    failures.push("⌥⌘B did not hide the panel")
    return
  }
  const hidden = await windowRead(
    run,
    conversationId,
    step,
    " panel hidden",
    failures,
    (said) => {
      const panel = said.windows?.[0]?.panel
      return (
        panel?.open === "closed" &&
        samePanelTabs(panel, shown) &&
        panel.front?.id === shown.front.id
      )
    },
  )
  if (!hidden) return
  await page.keyboard.press("Meta+Alt+KeyB")
  if (
    !(await waitFor(
      async () =>
        (await page.locator("#workspace-panel").getAttribute("aria-hidden")) === null,
      3_000,
    ))
  ) {
    failures.push("⌥⌘B did not show the panel")
    return
  }
  const focusedKey = () => page.locator(css.focusedPane).getAttribute("data-pane-key")
  const from = await focusedKey()
  await page.locator(`${css.pane}:not([data-pane-focused]) textarea`).click()
  if (!(await waitFor(async () => (await focusedKey()) !== from, 5_000))) {
    failures.push("clicking the other pane did not bring its chat to the front")
    return
  }
  const elsewhere = await windowRead(
    run,
    run.main.id,
    step,
    " panel other chat",
    failures,
    (said) => {
      const panel = said.windows?.[0]?.panel
      return (
        said.you?.threadId === run.main.id &&
        panel?.open === "open" &&
        panel.tabs?.length === 0 &&
        panel.front === undefined
      )
    },
  )
  if (!elsewhere) return
  const backFrom = await focusedKey()
  await page.locator(`${css.pane}:not([data-pane-focused]) textarea`).click()
  if (!(await waitFor(async () => (await focusedKey()) !== backFrom, 5_000))) {
    failures.push("clicking the first chat did not bring it back to the front")
    return
  }
  // Coming back draws the front tab again. Leave only after its document
  // has loaded, so a later chat does not abort that sandbox request.
  if (!(await panelAppReady(page, 'body[data-talk-state="live"]'))) {
    failures.push("the talk board's panel frame was still loading when the step left it")
    return
  }
  await windowRead(run, conversationId, step, " panel back", failures, (said) => {
    const panel = said.windows?.[0]?.panel
    return (
      panel?.open === "open" &&
      samePanelTabs(panel, shown) &&
      panel.front?.id === shown.front.id
    )
  })
  // Leave the panel closed, as the step found it: a later window read measures
  // the panes against the window's edge.
  await page.keyboard.press("Meta+Alt+KeyB")
  if (
    !(await waitFor(
      async () =>
        (await page.locator("#workspace-panel").getAttribute("aria-hidden")) === "true",
      3_000,
    ))
  )
    failures.push("⌥⌘B did not hide the panel again")
}

function tabIdBelongs(tab, conversationId) {
  try {
    const id = JSON.parse(tab.id)
    return Array.isArray(id) && id[0] === conversationId
  } catch {
    return false
  }
}

function samePanelTabs(left, right) {
  const key = (tab) => `${tab.plugin}\0${tab.id}`
  const a = [...(left?.tabs ?? [])].map(key).sort()
  const b = [...(right?.tabs ?? [])].map(key).sort()
  return a.length === b.length && a.every((each, index) => each === b[index])
}

/**
 * The front panel tab's app document has `selector`. That tab is the only
 * panel frame: the next tab, or another chat, drops it, and a sandbox
 * document still on the wire is reported `net::ERR_ABORTED`.
 */
async function panelAppReady(page, selector) {
  try {
    const { app } = await appFrame(page, "panel", 20_000)
    await app.waitForSelector(selector, { timeout: 20_000 })
    return true
  } catch {
    return false
  }
}

/** The inline app whose document has `selector`, or null once `timeout` passes. */
async function inlineApp(page, selector, timeout = 20_000) {
  const until = Date.now() + timeout
  while (Date.now() < until) {
    const elements = await page.$$(selectorFor.appFrameIn("inline"))
    for (const element of elements) {
      const proxy = await element.contentFrame()
      const app = proxy?.childFrames()[0]
      if (app && !app.isDetached() && (await app.$(selector))) return app
    }
    await sleep(100)
  }
  return null
}

/**
 * `oneHeaderPerChat` once the panes come to rest after a column folds or
 * opens: what it measures is read again until it holds, or the columns'
 * motion has had its time; what still fails then is the step's.
 */
async function headersLand(page, when, failures) {
  let last = []
  await waitFor(async () => {
    last = []
    await oneHeaderPerChat(page, when, last)
    return last.length === 0
  }, 5_000)
  failures.push(...last)
}

/**
 * The chats have no tabs (C1): no tab strip, and each top-row pane has one header —
 * its name, menu and close — in the titlebar's row, none of it on the
 * window's controls (the cluster on the left, the panel's own on the
 * right), and its picture up to the window's top edge, behind them.
 */
async function oneHeaderPerChat(page, when, failures) {
  const state = await page.evaluate(
    ({ titlebar, pane, header }) => {
      const box = (e) => {
        const b = e.getBoundingClientRect()
        return { left: b.left, top: b.top, right: b.right, bottom: b.bottom }
      }
      const shown = (e) => e.getClientRects().length > 0
      return {
        bar: document.querySelector(titlebar).getBoundingClientRect().height,
        // The titlebar is unified with the window: no fill and no rule of its
        // own, so what is under it (the sidebar, a pane's picture) runs up.
        barPaint: (() => {
          const style = getComputedStyle(document.querySelector(titlebar))
          return { fill: style.backgroundColor, rule: style.boxShadow }
        })(),
        // Text the titlebar draws itself: a chat's name there is a tab again.
        barText: document.querySelector(titlebar).innerText.trim(),
        names: [...document.querySelectorAll(`${pane} .workspace-pane-name`)]
          .map((name) => name.textContent.trim())
          .filter(Boolean),
        controls: [
          ...document.querySelectorAll(
            `${titlebar} .workspace-titlebar-navigation button, ${titlebar} .workspace-titlebar-trailing button`,
          ),
        ]
          .filter(shown)
          .map(box),
        panes: [...document.querySelectorAll(pane)].map((each) => ({
          headers: [...each.querySelectorAll(header)].map((h) => ({
            box: box(h),
            parts: [...h.querySelectorAll("button, .workspace-pane-name")]
              .filter(shown)
              .map(box),
          })),
          box: box(each),
          scroll: {
            top: each.scrollTop,
            left: each.scrollLeft,
            height: each.scrollHeight,
            viewport: each.clientHeight,
            overflow: getComputedStyle(each).overflow,
          },
          picture: [...each.querySelectorAll(".desktop-header, .desktop-header-image")]
            .filter(shown)
            .map(box)[0],
        })),
      }
    },
    { titlebar: css.titlebar, pane: css.pane, header: css.paneHeader },
  )
  const overlaps = (a, b) =>
    a.left < b.right - 1 &&
    b.left < a.right - 1 &&
    a.top < b.bottom - 1 &&
    b.top < a.bottom - 1
  if (await chatTabs(page)) failures.push(`${when}: a tab strip is drawn for the chats`)
  if (state.barPaint.fill !== "rgba(0, 0, 0, 0)" || state.barPaint.rule !== "none")
    failures.push(
      `${when}: the titlebar paints a toolbar: ${JSON.stringify(state.barPaint)}`,
    )
  for (const name of state.names)
    if (state.barText.includes(name))
      failures.push(`${when}: the titlebar names the chat "${name}"`)
  for (const [at, pane] of state.panes.entries()) {
    const name = `${when}, pane ${at + 1}`
    if (pane.scroll.top !== 0 || pane.scroll.left !== 0)
      failures.push(`${name}: its root scrolled: ${JSON.stringify(pane.scroll)}`)
    if (pane.headers.length !== 1) {
      failures.push(`${name}: ${pane.headers.length} headers, not one`)
      continue
    }
    const [header] = pane.headers
    if (header.box.top < -1 || header.box.bottom > state.bar + 1)
      failures.push(
        `${name}: its header is not in the titlebar row: ${JSON.stringify({ header: header.box, pane: pane.box, scroll: pane.scroll })}`,
      )
    for (const part of header.parts)
      for (const control of state.controls)
        if (overlaps(part, control))
          failures.push(
            `${name}: its header sits on a window control: ${JSON.stringify({ part, control })}`,
          )
    if (
      pane.picture &&
      (pane.picture.top > 0.5 || pane.picture.left > pane.box.left + 0.5)
    )
      failures.push(
        `${name}: its picture does not reach the window's top and its pane's left: ${JSON.stringify({ picture: pane.picture, pane: pane.box })}`,
      )
  }
  return state
}

async function flatPanes(page, failures) {
  const now = async () => ({
    panes: await page.locator(css.pane).count(),
    hairlines: await page.locator(`${css.chat} ${css.paneEdge}[data-axis="x"]`).count(),
    broken: await flatSurfaceFailures(page),
    // Room between each pane's composer and the pane's right edge: one
    // gutter in every pane, a narrow one too (UI audit #27).
    gutters: await page.locator(css.pane).evaluateAll((panes) =>
      panes.map((pane) => {
        const composer = pane.querySelector(".workspace-dock .desktop-composer")
        return composer
          ? Math.round(
              pane.getBoundingClientRect().right - composer.getBoundingClientRect().right,
            )
          : null
      }),
    ),
  })
  const holds = (state) =>
    state.panes === 2 &&
    state.hairlines === 1 &&
    state.broken.length === 0 &&
    state.gutters.every((gutter) => gutter !== null && gutter >= 16)
  if (await waitFor(async () => holds(await now()), 10_000)) return
  failures.push(`the panes are not one flat surface: ${JSON.stringify(await now())}`)
}

async function homeBesideNamed(page, failures) {
  await page.keyboard.press(keys.newSessionBeside)
  if (
    !(await waitFor(async () => (await page.locator(css.pane).count()) === 2, 10_000))
  ) {
    failures.push(
      `a new session beside left ${await page.locator(css.pane).count()} panes, not 2`,
    )
    return
  }
  const home = page.locator(css.focusedPane)
  const named = await waitFor(
    async () =>
      (await home.locator(css.paneHome).count()) === 1 &&
      (await home
        .locator("[data-shown] .workspace-pane-title")
        .textContent()
        .catch(() => "")) === "New session",
    5_000,
  )
  if (!named)
    failures.push(
      `the new session beside is not named: ${JSON.stringify(
        await home.locator(".workspace-pane-title").allTextContents(),
      )}`,
    )
  // A third pane changes the arrangement while this home's scene is already
  // drawn: it stays drawn on every frame of the change.
  const scene = page.locator(`${css.paneHome} .desktop-night-scene[data-scene-complete]`)
  if (!(await waitFor(async () => (await scene.count()) === 1, 5_000))) {
    failures.push("the new session beside never finished drawing its scene")
    return
  }
  const split = await lookHolds(page, "a third pane beside a drawn scene")
  await page.keyboard.press(keys.newSessionBeside)
  if (
    !(await waitFor(async () => (await page.locator(css.pane).count()) === 3, 10_000))
  ) {
    failures.push(
      `another session beside left ${await page.locator(css.pane).count()} panes, not 3`,
    )
    return
  }
  await split(failures)
  // Close both homes: the focused new one, then the first, focused by a click.
  for (const left of [2, 1]) {
    const focused = page.locator(css.focusedPane)
    if ((await focused.locator(css.paneHome).count()) !== 1)
      await page
        .locator(css.paneHome)
        .first()
        .click({ position: { x: 20, y: 120 } })
    await page.keyboard.press(keys.closePane)
    if (
      !(await waitFor(
        async () => (await page.locator(css.pane).count()) === left,
        10_000,
      ))
    ) {
      failures.push(`⌘W left ${await page.locator(css.pane).count()} panes, not ${left}`)
      return
    }
  }
}

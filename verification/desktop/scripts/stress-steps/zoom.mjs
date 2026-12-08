import { css, keys, selectorFor } from "../lib/selectors.mjs"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import { unlockRequestedVault } from "../lib/vault.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import windowZoom from "../../../../src/host/window-zoom.json" with { type: "json" }
import { closeSettings } from "../lib/stress-shared.mjs"
import { LIGHTS_END, titlebarStart } from "../lib/stress-shared/desktop.mjs"
import replyStep from "./reply.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "zooms",
  default: 1,
  what: "times the window is zoomed in twice with ⌘=, a message sent at that zoom, the window reloaded, then zoomed out with ⌘- and back to 100% with ⌘0: the host is asked for each zoom once and again at launch, the sidebar's rows and icons keep the one row's size, the titlebar's controls stay clear of the traffic lights, nothing runs past the window's edge, and ⇧⌘A still opens the Agents overview",
  after: 150,
}

/**
 * zoom: the sidebar's channels, section labels and Agents entry are
 * each one row tall, their icons one icon wide and their words
 * the row's size (the one row, `styles.css`), no smaller than
 * 32px, 16px and 14px; ⌘= twice asks the host for 110% then
 * 125%, once each, and the root says 125% only once the host
 * has; the window, laid out as the webview lays a page out at
 * that zoom, runs nothing past its edge, keeps the titlebar's
 * first control clear of the traffic lights (which the zoom
 * does not scale) and the rows their size; a message sent at
 * that zoom is answered; a reload asks the host for 125%
 * again and nothing else; ⌘- steps back to 110% and ⌘0 to
 * 100%, where the titlebar starts where it did; and ⇧⌘A, the
 * Agents overview's key now ⌘0 is the zoom's, opens it
 */
export default async function zoomStep(run, step, failures) {
  await run.exclusive(async () => {
    const page = run.page
    const size = page.viewportSize()
    if (!size) throw new Error("the window has no viewport to zoom")
    // The sidebar open, as a person sizing it up has it.
    const folded = await page.evaluate(
      (workspace) => document.querySelector(workspace)?.dataset.sidebar !== "open",
      css.workspace,
    )
    if (folded) await page.keyboard.press(keys.toggleSidebar)
    await sidebarOnTheRow(page, "at 100%", failures)
    const start = await zoomNow(page)
    // Never zoomed, or back at 100% after an earlier zoom step.
    if (start.root !== "1" || (start.stored !== null && start.stored !== "1"))
      failures.push(`the window started zoomed: ${JSON.stringify(start)}`)
    const rest = await titlebarStart(page)
    // Zoomed to `zoom` by its key: the host is asked for it once, the root
    // says it once the host has, and it is remembered.
    const zoomed = async (key, zoom, asked) => {
      await page.keyboard.press(key)
      const want = { root: String(zoom), stored: String(zoom), asked }
      const came = await waitFor(
        async () => JSON.stringify(await zoomNow(page)) === JSON.stringify(want),
        5_000,
      )
      if (!came)
        failures.push(
          `${key}: the zoom is ${JSON.stringify(await zoomNow(page))}, not ${JSON.stringify(want)}`,
        )
      // The page as the webview lays it out at that zoom: the same window,
      // that many times fewer of the page's own pixels across and down.
      await page.setViewportSize({
        width: Math.round(size.width / zoom),
        height: Math.round(size.height / zoom),
      })
      return came
    }
    try {
      const [, up, upAgain] = windowZoom.steps.filter(
        (each) => each >= windowZoom.default,
      )
      if (!(await zoomed(keys.zoomIn, up, [...start.asked, up]))) return
      if (!(await zoomed(keys.zoomIn, upAgain, [...start.asked, up, upAgain]))) return
      await zoomedWindowHolds(page, upAgain, failures)
      await sidebarOnTheRow(page, `at ${upAgain * 100}%`, failures)
      // The workspace still takes a message at that zoom.
      await replyStep(run, step, failures)
      if (failures.length) return
      // Remembered: a launch asks the host for it again, and for nothing else.
      await page.reload()
      await page
        .locator(selectorFor.sessionListRowFor(run.main.id))
        .waitFor({ timeout: 30_000 })
      await unlockRequestedVault(run.client, run.page)
      await openStressConversation(run.page, run.main.id, run.main.title)
      const relaunched = { root: String(upAgain), stored: String(upAgain) }
      const again = await waitFor(async () => {
        const now = await zoomNow(page)
        return (
          now.root === relaunched.root &&
          now.stored === relaunched.stored &&
          now.asked.join() === String(upAgain)
        )
      }, 10_000)
      if (!again)
        failures.push(
          `after a reload the zoom is ${JSON.stringify(await zoomNow(page))}, not ${upAgain} asked of the host once`,
        )
      await zoomedWindowHolds(page, upAgain, failures)
      if (!(await zoomed(keys.zoomOut, up, [upAgain, up]))) return
      if (
        !(await zoomed(keys.zoomReset, windowZoom.default, [
          upAgain,
          up,
          windowZoom.default,
        ]))
      )
        return
      await sidebarOnTheRow(page, "back at 100%", failures)
      const back = await titlebarStart(page)
      if (Math.abs(back.control - rest.control) > 0.5)
        failures.push(
          `back at 100% the titlebar's first control starts at ${back.control}, not ${rest.control}`,
        )
      // Settings holds the workspace's keys back while it is open, and
      // lets the window's zoom by.
      const asked = [upAgain, up, windowZoom.default]
      await page.keyboard.press(keys.settings)
      await page.locator(css.settings).waitFor({ timeout: 5_000 })
      const inSettings =
        (await zoomed(keys.zoomIn, up, [...asked, up])) &&
        (await zoomed(keys.zoomReset, windowZoom.default, [
          ...asked,
          up,
          windowZoom.default,
        ]))
      await closeSettings(page)
      if (!inSettings) return
      // ⌘0 is the zoom's now; the Agents overview answers to ⇧⌘A.
      await page.keyboard.press(keys.overview)
      const content = () =>
        page.evaluate(
          (workspace) => document.querySelector(workspace)?.dataset.content,
          css.workspace,
        )
      if (!(await waitFor(async () => (await content()) === "agents", 5_000)))
        failures.push(`⇧⌘A did not open the Agents overview (content ${await content()})`)
      // Escape goes back to the panes; with one group shown alone the
      // first shows every group again and the next leaves.
      await page.keyboard.press("Escape")
      if (!(await waitFor(async () => (await content()) !== "agents", 1_000)))
        await page.keyboard.press("Escape")
      if (!(await waitFor(async () => (await content()) !== "agents", 5_000)))
        failures.push("Escape, pressed twice, did not leave the Agents overview")
    } finally {
      // Whatever failed, the next step gets the window at 100% and full size.
      await page.setViewportSize(size)
      const end = await zoomNow(page)
      if (end.root !== "1" || (end.stored !== null && end.stored !== "1"))
        await page.keyboard.press(keys.zoomReset)
      if (folded) await page.keyboard.press(keys.toggleSidebar)
    }
  })
}

/**
 * The window's zoom as each of its three holders has it: the page's root
 * (what the host has applied), the webview's storage (what is remembered),
 * and the host (every zoom it was asked for since this page loaded).
 */
function zoomNow(page) {
  return page.evaluate(() => ({
    root: document.documentElement.dataset.zoom ?? null,
    stored: window.localStorage.getItem("nessa.desktop.zoom"),
    asked: [...window.__fakeHostZooms],
  }))
}

/**
 * The window at `zoom`, laid out in that many times fewer of its own pixels:
 * nothing runs past its edges, and the titlebar's first control starts at
 * the window controls' inset, which is the traffic lights' room in the
 * page's pixels (the host draws them in screen points, whatever the zoom).
 */
async function zoomedWindowHolds(page, zoom, failures) {
  const holds = async () => {
    const edges = await page.evaluate((frame) => {
      const box = document.querySelector(frame)?.getBoundingClientRect()
      return {
        scroll: [
          document.documentElement.scrollWidth,
          document.documentElement.scrollHeight,
        ],
        window: [innerWidth, innerHeight],
        frame: box ? [box.right, box.bottom] : null,
      }
    }, css.workspaceWindow)
    const at = await titlebarStart(page)
    const fits =
      edges.frame !== null &&
      edges.scroll[0] <= edges.window[0] &&
      edges.scroll[1] <= edges.window[1] &&
      edges.frame[0] <= edges.window[0] + 0.5 &&
      edges.frame[1] <= edges.window[1] + 0.5
    const clear =
      Math.abs(at.control - at.inset) <= 0.5 && at.control >= LIGHTS_END / zoom - 0.5
    return { ok: fits && clear, edges, control: at.control, inset: at.inset }
  }
  if (await waitFor(async () => (await holds()).ok, 5_000)) return
  failures.push(
    `at ${zoom * 100}% the window does not hold: ${JSON.stringify(await holds())} (the lights end at ${LIGHTS_END / zoom})`,
  )
}

/**
 * Every row of the sidebar is the one row (`--desktop-row-*`, `styles.css`):
 * each channel, the Agents entry and each section's label one row tall, each
 * row's icon one icon wide and tall, and each row's words the row's size. The
 * row itself is no smaller than the size this was made for.
 */
async function sidebarOnTheRow(page, when, failures) {
  const read = await page.evaluate((sidebar) => {
    const side = document.querySelector(sidebar)
    if (!side) return null
    // A token may be a calc() or another token: resolved by laying it out.
    const probe = document.createElement("div")
    probe.style.cssText =
      "position:absolute;visibility:hidden;height:var(--desktop-row-height);" +
      "width:var(--desktop-row-icon);font-size:var(--desktop-row-text)"
    side.append(probe)
    const row = {
      height: probe.getBoundingClientRect().height,
      icon: probe.getBoundingClientRect().width,
      text: parseFloat(getComputedStyle(probe).fontSize),
    }
    probe.remove()
    const shown = (element) => element.getBoundingClientRect().height > 0
    const rows = [
      ...side.querySelectorAll(
        '[data-slot="sidebar-menu-item-row"] > [data-size], .workspace-section-head',
      ),
    ].filter(shown)
    const controls = [
      ...side.querySelectorAll('[data-slot="sidebar-menu-item-row"] > [data-size]'),
    ].filter(shown)
    const icons = [...side.querySelectorAll(".workspace-row-icon svg")].filter(shown)
    return {
      row,
      heights: [...new Set(rows.map((each) => each.getBoundingClientRect().height))],
      texts: [
        ...new Set(controls.map((each) => parseFloat(getComputedStyle(each).fontSize))),
      ],
      icons: [
        ...new Set(
          icons.flatMap((each) => {
            const box = each.getBoundingClientRect()
            return [box.width, box.height]
          }),
        ),
      ],
      counts: [rows.length, controls.length, icons.length],
    }
  }, css.sidebar)
  const only = (list, value) =>
    list.length > 0 && list.every((each) => Math.abs(each - value) <= 0.01)
  if (
    read === null ||
    !(read.row.height >= 32 && read.row.icon >= 16 && read.row.text >= 14) ||
    !only(read.heights, read.row.height) ||
    !only(read.texts, read.row.text) ||
    !only(read.icons, read.row.icon)
  )
    failures.push(
      `${when} the sidebar's rows are not the one row: ${JSON.stringify(read)}`,
    )
}

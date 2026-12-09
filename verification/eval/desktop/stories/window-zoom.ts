import assert from "node:assert/strict"
import type { Page } from "playwright"
import windowZoom from "../../../../src/host/window-zoom.json" with { type: "json" }
import { gateway, mock, openSettings, story, waitFor } from "../../src/index.ts"
import { closeSettings } from "../../src/window-settings.ts"
import { chatRow } from "../pages/rows.ts"
import {
  LIGHTS_END,
  assertSidebarOnTheRow,
  createChatInWindow,
  sendAndExpectReply,
  titlebarStart,
} from "../pages/workspace.ts"

async function zoomNow(page: Page, zooms: () => Promise<readonly number[]>) {
  const dom = await page.evaluate(() => ({
    root: document.documentElement.dataset.zoom ?? null,
    stored: window.localStorage.getItem("nessa.desktop.zoom"),
  }))
  return { ...dom, asked: await zooms() }
}

async function assertZoomedWindowHolds(
  page: Page,
  zoom: number,
  abort: AbortSignal,
): Promise<void> {
  const read = async () => {
    const edges = await page.evaluate(() => {
      const box = document.querySelector(".workspace-window")?.getBoundingClientRect()
      return {
        scroll: [
          document.documentElement.scrollWidth,
          document.documentElement.scrollHeight,
        ],
        window: [window.innerWidth, window.innerHeight],
        frame: box ? [box.right, box.bottom] : null,
      }
    })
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
  const settled = await waitFor(
    read,
    (state) => state.ok,
    abort,
    `window at ${zoom * 100}% to fit edges and clear traffic lights`,
  )
  assert.equal(settled.ok, true)
}

export default story(
  {
    rule: "ZOOM-001",
    scenario: "zoom-steps-persist-and-fit",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const window = await people.owner.window("chromium", { host: "desktop" })
    const host = window.host
    assert.ok(host, "the window opened with its desktop host")
    const page = window.page
    const size = page.viewportSize()
    assert.ok(size, "the window has a viewport")

    const chatId = await createChatInWindow(
      page,
      client,
      agent,
      "initial zoom check",
      "zoom ready",
      abort,
    )

    const folded = await page.evaluate(
      () =>
        (document.querySelector("[data-workspace]") as HTMLElement | null)?.dataset
          .sidebar !== "open",
    )
    if (folded) await page.keyboard.press("ControlOrMeta+KeyB")
    await assertSidebarOnTheRow(page, "at 100%")

    const zooms = async () => (await host.asked()).zooms
    const start = await zoomNow(page, zooms)
    assert.equal(start.root, "1")
    assert.ok(start.stored === null || start.stored === "1")
    const rest = await titlebarStart(page)

    const stepZoom = async (
      key: string,
      zoom: number,
      expectedAsked: readonly number[],
    ) => {
      await page.keyboard.press(key)
      const want = { root: String(zoom), stored: String(zoom), asked: expectedAsked }
      await waitFor(
        () => zoomNow(page, zooms),
        (now) => JSON.stringify(now) === JSON.stringify(want),
        abort,
        `${key} to zoom to ${zoom}`,
      )
      await page.setViewportSize({
        width: Math.round(size.width / zoom),
        height: Math.round(size.height / zoom),
      })
    }

    const [, up, upAgain] = windowZoom.steps.filter((each) => each >= windowZoom.default)
    await stepZoom("ControlOrMeta+Equal", up, [...start.asked, up])
    await stepZoom("ControlOrMeta+Equal", upAgain, [...start.asked, up, upAgain])
    await assertZoomedWindowHolds(page, upAgain, abort)
    await assertSidebarOnTheRow(page, `at ${upAgain * 100}%`)
    await sendAndExpectReply(page, agent, "reply while zoomed", "answered zoomed", abort)

    await page.reload()
    const row = chatRow(page, chatId).first()
    await waitFor(
      () => row.count(),
      (count) => count > 0,
      abort,
      "chat row after reload",
    )
    await row.click()
    await waitFor(
      () => zoomNow(page, zooms),
      (now) =>
        now.root === String(upAgain) &&
        now.stored === String(upAgain) &&
        now.asked.join() === String(upAgain),
      abort,
      "zoom to persist at 125% across reload",
    )
    await assertZoomedWindowHolds(page, upAgain, abort)

    await stepZoom("ControlOrMeta+Minus", up, [upAgain, up])
    await stepZoom("ControlOrMeta+Digit0", windowZoom.default, [
      upAgain,
      up,
      windowZoom.default,
    ])
    await assertSidebarOnTheRow(page, "back at 100%")
    const back = await titlebarStart(page)
    assert.ok(Math.abs(back.control - rest.control) <= 0.5)

    const asked = [upAgain, up, windowZoom.default]
    await openSettings(page, abort, "Appearance")
    await stepZoom("ControlOrMeta+Equal", up, [...asked, up])
    await stepZoom("ControlOrMeta+Digit0", windowZoom.default, [
      ...asked,
      up,
      windowZoom.default,
    ])
    await closeSettings(page, abort)

    await page.keyboard.press("ControlOrMeta+Shift+KeyA")
    const content = () =>
      page.evaluate(
        () =>
          (document.querySelector("[data-workspace]") as HTMLElement | null)?.dataset
            .content ?? null,
      )
    await waitFor(
      content,
      (value) => value === "agents",
      abort,
      "⇧⌘A to open Agents overview",
    )
    await page.keyboard.press("Escape")
    const firstEscape = AbortSignal.any([abort, AbortSignal.timeout(1_000)])
    const leftOnFirst = await waitFor(
      content,
      (value) => value !== "agents",
      firstEscape,
      "first Escape to leave Agents overview",
    ).then(
      () => true,
      () => false,
    )
    if (!leftOnFirst) {
      await page.keyboard.press("Escape")
      await waitFor(
        content,
        (value) => value !== "agents",
        abort,
        "Escape to leave Agents overview",
      )
    }
    assert.deepEqual(window.errors(), [])
  },
)

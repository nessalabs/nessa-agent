import assert from "node:assert/strict"
import type { Locator } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import {
  CODE_LINES,
  MATH_LINES,
  TABLE_LINES,
  assertCodeBlocksShowCode,
} from "../pages/rich-reply.ts"
import { chatRow } from "../pages/rows.ts"
import { createChatInWindow, sendAndExpectReply } from "../pages/workspace.ts"

const WORKSPACE = "[data-workspace]"
const STILL_LOOKS = 5
const SETTLE_TIMEOUT_MS = 15_000

type ColumnState = {
  readonly panel: string | undefined
  readonly sidebar: string | undefined
  readonly list: string | undefined
}

export default story(
  {
    rule: "SWIPE-001",
    scenario: "sideways-swipe-keeps-columns-and-scrolls-wide-blocks",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const window = await people.owner.window("chromium")
    const page = window.page

    const chatId = await createChatInWindow(
      page,
      client,
      agent,
      "open chat for swipe check",
      "swipe check ready",
      abort,
    )

    const richBody = [
      "Tables: swipe fixture",
      "",
      ...TABLE_LINES,
      "",
      ...CODE_LINES,
      "",
      ...MATH_LINES,
    ].join("\n")

    await agent.queueTurn({
      steps: [{ do: "text", chunks: [richBody] }, { do: "end" }],
    })
    await page
      .getByRole("textbox", { name: "Message" })
      .first()
      .fill("render wide blocks")
    await page.getByRole("button", { name: "Send" }).first().click()

    const message = page
      .locator('.workspace-message[data-role="agent"]')
      .filter({ hasText: "Tables: swipe fixture" })
    const port = message
      .locator('[data-slot="markdown-table"]')
      .nth(1)
      .locator('[data-slot="table-container"]')
    await waitFor(
      () => port.count(),
      (count) => count === 1,
      abort,
      "wide table to render for swipe check",
    )
    await assertCodeBlocksShowCode(message, abort)
    const code = message.locator('[data-slot="code-block"]').nth(1)

    const columns = (): Promise<ColumnState> =>
      page.evaluate((css) => {
        const el = document.querySelector(css) as HTMLElement | null
        return {
          panel: el?.dataset.panel,
          sidebar: el?.dataset.sidebar,
          list: el?.dataset.list,
        }
      }, WORKSPACE)
    const matchesColumns = (now: ColumnState, want: ColumnState) =>
      now.panel === want.panel && now.sidebar === want.sidebar && now.list === want.list

    const start = await columns()
    if (start.sidebar !== "open") await page.keyboard.press("ControlOrMeta+KeyB")
    if (start.list !== "open") await page.keyboard.press("ControlOrMeta+Alt+KeyS")
    if (start.panel !== "open") await page.keyboard.press("ControlOrMeta+Alt+KeyB")

    const allOpen: ColumnState = { panel: "open", sidebar: "open", list: "open" }
    await waitFor(
      columns,
      (now) => matchesColumns(now, allOpen),
      abort,
      "sidebar, session list, and right panel to open",
    )

    const input = await page.context().newCDPSession(page)
    let syntheticClock = 1
    const stillBox = async (over: Locator) => {
      let last = ""
      let held = 0
      const box = await waitFor(
        async () => {
          await over.scrollIntoViewIfNeeded()
          const now = await over.boundingBox()
          const seen = JSON.stringify(now)
          held = now !== null && seen === last ? held + 1 : 0
          last = seen
          return now
        },
        () => held >= STILL_LOOKS,
        AbortSignal.any([abort, AbortSignal.timeout(SETTLE_TIMEOUT_MS)]),
        "swipe target to stop moving",
      )
      assert.ok(box, "swipe target has bounding box")
      return box
    }
    const swipe = async (
      over: Locator,
      x: number | readonly number[],
      events = 8,
    ): Promise<void> => {
      const box = await stillBox(over)
      const point = {
        x: Math.round(box.x + Math.min(box.width / 2, 120)),
        y: Math.round(box.y + Math.min(box.height / 2, 12)),
      }
      const onIt = await over.evaluate(
        (element, targetPoint) =>
          element.contains(document.elementFromPoint(targetPoint.x, targetPoint.y)) &&
          document
            .elementFromPoint(targetPoint.x, targetPoint.y)
            ?.closest(".workspace-chat, .workspace-sidebar, .workspace-list") !== null,
        point,
      )
      assert.equal(onIt, true, `swipe target reachable at ${JSON.stringify(point)}`)
      await page.mouse.move(point.x, point.y)
      syntheticClock += 1
      const xs = Array.isArray(x)
        ? (x as readonly number[])
        : Array.from({ length: events }, () => x as number)
      for (const [index, deltaX] of xs.entries()) {
        await input.send("Input.dispatchMouseEvent", {
          type: "mouseWheel",
          x: point.x,
          y: point.y,
          deltaX,
          deltaY: 0,
          timestamp: syntheticClock + index * 0.016,
        })
      }
      await page.evaluate(
        () =>
          new Promise<void>((done) =>
            requestAnimationFrame(() => requestAnimationFrame(() => done())),
          ),
      )
    }

    const expectColumns = async (label: string, want: ColumnState) => {
      const now = await columns()
      assert.deepEqual(now, want, `${label} kept columns unchanged`)
    }

    const hiddenTable = await port.evaluate((each) => each.scrollWidth - each.clientWidth)
    assert.ok(hiddenTable > 1, "wide table scrolls horizontally")
    const tableBefore = await port.evaluate((each) => each.scrollLeft)
    await swipe(port, 15)
    await expectColumns("swipe over wide table", allOpen)
    await waitFor(
      () => port.evaluate((each) => each.scrollLeft),
      (left) => left > tableBefore,
      AbortSignal.any([abort, AbortSignal.timeout(SETTLE_TIMEOUT_MS)]),
      "swipe over wide table to scroll it",
    )

    const readCodeScroll = async () => {
      if ((await code.count()) === 0) return null
      return code.evaluate((block) => {
        const walk = (root: ParentNode): number | null => {
          for (const each of Array.from(root.querySelectorAll("*"))) {
            const overflow = getComputedStyle(each).overflowX
            if (
              each.scrollWidth > each.clientWidth + 1 &&
              (overflow === "auto" || overflow === "scroll")
            ) {
              return each.scrollLeft
            }
            const inner = each.shadowRoot ? walk(each.shadowRoot) : null
            if (inner !== null) return inner
          }
          return null
        }
        return walk(block)
      })
    }
    await code.scrollIntoViewIfNeeded()
    const codeBefore = await waitFor(
      readCodeScroll,
      (scroll) => scroll !== null,
      abort,
      "wide code block scroller to mount",
    )
    assert.ok(codeBefore !== null)
    await swipe(code, 15)
    await expectColumns("swipe over wide code block", allOpen)
    await waitFor(
      readCodeScroll,
      (scroll) => scroll !== null && scroll > codeBefore,
      AbortSignal.any([abort, AbortSignal.timeout(SETTLE_TIMEOUT_MS)]),
      "swipe over wide code block to scroll it",
    )

    const words = message.locator("p").first()
    const fling = [15, 15, 15, 15, 15, 15, 8, 4, 2, 1, 0.5]
    const fading = [15, 15, 15, 15, 15, 15, 12, 10, 8, 6, 5, 4, 3]
    const picking = [4, 8, 14, 18, 18, 18, 18, 18]
    const neg = (xs: readonly number[]) => xs.map((each) => -each)

    for (const [label, x, events] of [
      ["swipe left", 15, 8],
      ["fling left", 15, 30],
      ["two swipes left", [...fling, ...fling], 0],
      ["second swipe while fading", [...fading, ...picking], 0],
      ["swipe right", -15, 8],
      ["two swipes right", neg([...fling, ...fling]), 0],
    ] as const) {
      await swipe(words, x, events)
      await expectColumns(`${label} over chat`, allOpen)
    }

    const inSidebar = page.locator(".workspace-sidebar .agents-overview-entry").first()
    const listHead = page.locator(".workspace-list .desktop-column-title").first()
    for (const [label, over] of [
      ["sidebar", inSidebar],
      ["session list", listHead],
    ] as const) {
      await swipe(over, 15)
      await expectColumns(`swipe left over ${label}`, allOpen)
      await swipe(over, -15)
      await expectColumns(`swipe right over ${label}`, allOpen)
    }

    const row = chatRow(page, chatId).first()
    const rowStart = (await row.boundingBox())?.x
    assert.ok(rowStart !== undefined, "session row has x position")
    for (const [label, deltaX] of [
      ["swipe left over session row", 40],
      ["swipe right over session row", -40],
    ] as const) {
      await row.scrollIntoViewIfNeeded()
      await row.hover()
      await row.evaluate((element, dx) => {
        for (let index = 0; index < 6; index += 1) {
          element.dispatchEvent(
            new WheelEvent("wheel", { deltaX: dx, bubbles: true, cancelable: true }),
          )
        }
      }, deltaX)
      await page.evaluate(
        () =>
          new Promise<void>((done) =>
            requestAnimationFrame(() => requestAnimationFrame(() => done())),
          ),
      )
      await expectColumns(label, allOpen)
      const nowX = (await row.boundingBox())?.x
      assert.ok(nowX !== undefined && Math.abs(nowX - rowStart) <= 1)
      assert.equal(
        await row.locator("xpath=..").locator('[data-slot*="swipe"]').count(),
        0,
      )
    }

    await page.keyboard.press("ControlOrMeta+Alt+KeyS")
    await page.keyboard.press("ControlOrMeta+KeyB")
    const folded: ColumnState = { ...allOpen, sidebar: "closed", list: "closed" }
    await waitFor(
      columns,
      (now) => matchesColumns(now, folded),
      abort,
      "sidebars to fold via keyboard shortcuts",
    )
    await swipe(words, -15)
    await expectColumns("swipe right with sidebars folded", folded)
    await swipe(words, -15, 30)
    await expectColumns("fling right with sidebars folded", folded)

    await page.keyboard.press("ControlOrMeta+KeyB")
    await page.keyboard.press("ControlOrMeta+Alt+KeyS")
    await waitFor(
      columns,
      (now) => matchesColumns(now, allOpen),
      abort,
      "sidebars to reopen via keyboard shortcuts",
    )
    if (start.panel !== "open") await page.keyboard.press("ControlOrMeta+Alt+KeyB")

    await sendAndExpectReply(
      page,
      agent,
      "message after swiping",
      "answered after swiping",
      abort,
    )

    assert.deepEqual(window.errors(), [])
  },
)

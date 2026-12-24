import assert from "node:assert/strict"
import type { Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const TRANSCRIPT = ".workspace-transcript"
const WORK_TOGGLE = '[data-slot="tool-trace-line"]'
const LAST_STEP_ROW = 'div:last-child > [data-slot="tool-trace-step"]'
const EARLIER_ROW = '[data-slot="tool-trace-earlier"]'
const TOLERANCE = 1

type PressSample = {
  readonly missing: boolean
  readonly visible?: boolean
  readonly distanceBefore?: number
  readonly distance?: number
  readonly up?: number
  readonly down?: number
  readonly scrollDelta?: number
  readonly anchors?: readonly string[]
  readonly held?: boolean
}

function pressAndSample(page: Page, selector: string): Promise<PressSample> {
  return page.evaluate(
    ({ sel, transcriptSel }) =>
      new Promise<PressSample>((resolve) => {
        const scroller = document.querySelector(transcriptSel)
        const header = scroller?.querySelector(sel) as HTMLElement | null
        if (!scroller || !header) {
          resolve({ missing: true })
          return
        }
        const before = header.getBoundingClientRect().top
        const scrollBefore = scroller.scrollTop
        const view = scroller.getBoundingClientRect()
        const visible = before >= view.top - 1 && before <= view.bottom - 1
        const distanceBefore =
          scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight
        header.click()
        const tops: number[] = []
        const anchors: string[] = []
        let start: number | undefined
        const step = (now: number) => {
          if (start === undefined) start = now
          tops.push(header.getBoundingClientRect().top - before)
          anchors.push(getComputedStyle(scroller).overflowAnchor)
          const held = scroller.hasAttribute("data-disclosure-hold")
          const moving = Array.from(
            scroller.querySelectorAll('[data-slot="tool-trace"]'),
          ).some((trace) =>
            trace
              .getAnimations({ subtree: true })
              .some((animation) => animation.playState === "running"),
          )
          if ((tops.length < 2 || held || moving) && now - start < 1000) {
            requestAnimationFrame(step)
          } else {
            resolve({
              missing: false,
              visible,
              distanceBefore,
              distance:
                scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight,
              up: Math.max(0, ...tops.map((top) => -top)),
              down: Math.max(0, ...tops),
              scrollDelta: scroller.scrollTop - scrollBefore,
              anchors: Array.from(new Set(anchors)),
              held,
            })
          }
        }
        requestAnimationFrame(step)
      }),
    { sel: selector, transcriptSel: TRANSCRIPT },
  )
}

async function waitDisclosureSettled(page: Page, abort: AbortSignal): Promise<void> {
  await waitFor(
    () =>
      page.evaluate((transcriptSel) => {
        const scroller = document.querySelector(transcriptSel)
        if (!scroller) return false
        const moving = Array.from(
          scroller.querySelectorAll('[data-slot="tool-trace"]'),
        ).some((trace) =>
          trace
            .getAnimations({ subtree: true })
            .some((animation) => animation.playState === "running"),
        )
        return !scroller.hasAttribute("data-disclosure-hold") && !moving
      }, TRANSCRIPT),
    (settled) => settled,
    abort,
    "tool disclosure animation and hold to settle",
  )
}

async function pinTranscript(page: Page, atEnd: boolean): Promise<void> {
  await page.evaluate(
    ({ end, transcriptSel }) => {
      const scroller = document.querySelector(transcriptSel)
      if (scroller) scroller.scrollTop = end ? scroller.scrollHeight : 0
    },
    { end: atEnd, transcriptSel: TRANSCRIPT },
  )
  await page.evaluate(
    () =>
      new Promise<void>((resolve) =>
        requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
      ),
  )
}

function assertHeaderStable(sample: PressSample, label: string): void {
  assert.equal(sample.missing, false, `${label}: header missing`)
  assert.ok(
    (sample.up ?? 0) <= TOLERANCE,
    `${label}: moved up ${sample.up?.toFixed(1)}px`,
  )
  assert.ok(
    (sample.down ?? 0) <= TOLERANCE ||
      (sample.scrollDelta ?? 0) <= -(sample.down ?? 0) + TOLERANCE,
    `${label}: moved down ${sample.down?.toFixed(1)}px with scrollDelta ${sample.scrollDelta}`,
  )
  assert.equal(sample.held, false, `${label}: scroll hold cleared after motion`)
  assert.ok(
    sample.anchors?.includes("none"),
    `${label}: overflow-anchor turned off during disclosure`,
  )
}

export default story(
  {
    rule: "TOOLDISC-001",
    scenario: "tool-disclosure-header-stability-and-follow",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const opened = await people.owner.window("chromium")
    const page = opened.page
    await page.setViewportSize({ width: 1280, height: 720 })

    const chatId = await createChatInWindow(
      page,
      client,
      agent,
      "open chat for tool disclosure check",
      "tool disclosure check ready",
      abort,
    )

    const beforeView = await client.calls.sessions.get({ conversationId: chatId })
    const seen = new Set(beforeView.messages.map((message) => message.executionId))
    await agent.queueTurn({
      steps: [
        { do: "tool", title: "read_file", rawInput: { path: "src/a.ts" } },
        { do: "pause", ms: 250 },
        { do: "tool", title: "read_file", rawInput: { path: "src/b.ts" } },
        { do: "pause", ms: 250 },
        { do: "tool", title: "read_file", rawInput: { path: "src/c.ts" } },
        { do: "pause", ms: 250 },
        { do: "tool", title: "read_file", rawInput: { path: "src/d.ts" } },
        { do: "pause", ms: 250 },
        { do: "tool", title: "read_file", rawInput: { path: "src/e.ts" } },
        { do: "pause", ms: 250 },
        { do: "tool", title: "read_file", rawInput: { path: "src/f.ts" } },
        { do: "text", chunks: ["Completed six tool calls.\n\n".repeat(12)] },
        { do: "end" },
      ],
    })
    await page.getByRole("textbox", { name: "Message" }).first().fill("run 6 tools")
    await page.getByRole("button", { name: "Send" }).first().click()
    await waitFor(
      () => client.calls.sessions.get({ conversationId: chatId }),
      (view) =>
        view.messages.some(
          (message) => !seen.has(message.executionId) && message.status === "completed",
        ),
      abort,
      "five-tool turn to settle",
    )

    const line = page.locator(WORK_TOGGLE).first()
    await waitFor(
      () => line.count(),
      (count) => count > 0,
      abort,
      "folded tool trace line to appear",
    )

    await waitFor(
      () => page.locator('[data-slot="tool-trace"]').first().getAttribute("data-status"),
      (status) => status === "complete",
      abort,
      "the window to show the tool run settled",
    )
    await pinTranscript(page, true)
    if ((await line.getAttribute("aria-expanded")) === "true") {
      await line.evaluate((element) => (element as HTMLElement).click())
    }
    await waitDisclosureSettled(page, abort)
    await waitFor(
      () =>
        page.evaluate(
          () =>
            document
              .querySelector('.workspace-transcript [data-slot="tool-trace-body"]')
              ?.getBoundingClientRect().height ?? -1,
        ),
      (height) => height === 0,
      abort,
      "tool run to finish closing",
    )
    await pinTranscript(page, true)
    const openedEnd = await pressAndSample(page, WORK_TOGGLE)
    assert.equal(openedEnd.visible, true, "group-end header is visible")
    assertHeaderStable(openedEnd, "opening the run at end")
    assert.ok(
      (openedEnd.distance ?? 0) > (openedEnd.distanceBefore ?? 0) + 8,
      "opening the run grows distance from transcript end",
    )
    const waterfall = await page.evaluate(() => {
      const trace = document.querySelector(".workspace-work")
      return {
        axis: trace?.querySelector('[data-slot="tool-trace-axis"]')?.textContent ?? "",
        bars: trace?.querySelectorAll('[data-slot="tool-trace-bar"]').length ?? 0,
        mini: trace?.querySelector('[data-slot="tool-trace-mini-bar"]') !== null,
      }
    })
    assert.equal(waterfall.mini, true, "waterfall header draws mini-bar")
    assert.ok(waterfall.bars >= 3, `waterfall draws duration bars (${waterfall.bars})`)
    assert.ok(waterfall.axis.length > 0, "waterfall draws time axis")

    const closedEnd = await pressAndSample(page, WORK_TOGGLE)
    assertHeaderStable(closedEnd, "closing the run at end")

    await pinTranscript(page, false)
    const openedTop = await pressAndSample(page, WORK_TOGGLE)
    assert.equal(openedTop.visible, true, "group-away header is visible at top")
    assertHeaderStable(openedTop, "opening the run away from end")

    await pinTranscript(page, true)
    const stepSample = await pressAndSample(page, LAST_STEP_ROW)
    assert.equal(stepSample.visible, true, "step-end row is visible")
    assertHeaderStable(stepSample, "opening a tool call row")
    const cardState = await page.evaluate((selector) => {
      const row = document.querySelector(`.workspace-transcript ${selector}`)
      const detailsId = row?.getAttribute("aria-controls")
      const details = detailsId ? document.getElementById(detailsId) : null
      return {
        expanded: row?.getAttribute("aria-expanded") === "true",
        hasDetails: details !== null && details.getBoundingClientRect().height > 20,
      }
    }, LAST_STEP_ROW)
    assert.equal(cardState.expanded, true, "tool call row marks aria-expanded=true")
    assert.equal(cardState.hasDetails, true, "tool call details opened under row")

    const earlier = page.locator(EARLIER_ROW)
    await waitFor(
      () => earlier.count(),
      (count) => count > 0,
      abort,
      "folded earlier calls row to appear for 6-tool turn",
    )
    await page.evaluate((selector) => {
      const scroller = document.querySelector(".workspace-transcript")
      const header = scroller?.querySelector(selector) as HTMLElement | null
      if (scroller && header) scroller.scrollTop = Math.max(0, header.offsetTop - 48)
    }, EARLIER_ROW)
    const earlierSample = await pressAndSample(page, EARLIER_ROW)
    assert.equal(earlierSample.visible, true, "earlier calls row is visible")
    assertHeaderStable(earlierSample, "expanding earlier calls")

    await pinTranscript(page, true)
    const followed = await page.evaluate(
      (transcriptSel) =>
        new Promise<{ grew: number; distance: number; held: boolean }>((resolve) => {
          const scroller = document.querySelector(transcriptSel)
          const inner = scroller?.querySelector(".workspace-transcript-inner")
          if (!scroller || !inner) {
            resolve({ grew: 0, distance: 999, held: true })
            return
          }
          const node = document.createElement("div")
          node.dataset.followProbe = ""
          node.style.height = "120px"
          inner.append(node)
          let frames = 0
          const sample = () => {
            frames += 1
            const distance =
              scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight
            if (distance >= 24 && frames < 30) {
              requestAnimationFrame(sample)
              return
            }
            resolve({
              grew: node.getBoundingClientRect().height,
              distance,
              held: scroller.hasAttribute("data-disclosure-hold"),
            })
            node.remove()
          }
          requestAnimationFrame(sample)
        }),
      TRANSCRIPT,
    )
    assert.equal(followed.held, false, "disclosure hold is cleared during growth")
    assert.ok(followed.grew >= 100, "growth probe measured >= 100px")
    assert.ok(
      followed.distance < 24,
      `transcript stays pinned to end after growth (${followed.distance}px)`,
    )

    assert.deepEqual(opened.errors(), [])
  },
)

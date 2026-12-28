import assert from "node:assert/strict"
import type { Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import {
  type FrameStats,
  LONG_TASK_BUDGET_MS,
  measureFrames,
} from "../pages/frame-budget.ts"
import { messageText } from "../pages/composer.ts"

const WORKSPACE = "[data-workspace]"
const PANE = "[data-pane-key]"
const FOCUSED_PANE = "[data-pane-key][data-pane-focused]"
const CALIBRATION_RUNS = 5
const FIELD = "[data-composer-field]"

async function busyLoop(page: Page): Promise<void> {
  await page.evaluate(() => {
    let sum = 0
    for (let i = 0; i < 6_000_000; i++) sum += (i * 31) % 97
    return sum
  })
}

async function fastestLoop(page: Page, now: () => number): Promise<number> {
  const took: number[] = []
  for (let run = 0; run < CALIBRATION_RUNS; run += 1) {
    const started = now()
    await busyLoop(page)
    took.push(now() - started)
  }
  return Math.max(1, Math.min(...took))
}

function assertWithinBudget(label: string, stats: FrameStats): void {
  console.info(
    `[PERFBUDGET-001] ${label}: frames=${stats.frames} longestFrame=${stats.maxDeltaMs.toFixed(1)}ms longestTask=${stats.longestTaskMs.toFixed(1)}ms`,
  )
  assert.ok(
    stats.frames >= 2 &&
      Number.isFinite(stats.maxDeltaMs) &&
      Number.isFinite(stats.longestTaskMs),
    `${label}: missing frame samples (${JSON.stringify(stats)})`,
  )
  assert.ok(
    stats.longestTaskMs <= LONG_TASK_BUDGET_MS,
    `${label}: longest main-thread task ${stats.longestTaskMs.toFixed(1)}ms exceeded ${LONG_TASK_BUDGET_MS}ms budget`,
  )
}

export default story(
  {
    rule: "PERFBUDGET-001",
    scenario: "desktop-interactions-under-throttled-budget",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const windowHandle = await people.owner.window("chromium", { host: "desktop" })
    const { page } = windowHandle
    await page.setViewportSize({ width: 1600, height: 1000 })
    await waitFor(
      () => page.locator(PANE).count(),
      (count) => count >= 1,
      abort,
      "desktop panes to render before performance budget check",
    )

    const cdp = await page.context().newCDPSession(page)
    try {
      const plainMs = await fastestLoop(page, () => world.clock.wallNow())
      await cdp.send("Emulation.setCPUThrottlingRate", { rate: 4 })
      const throttledMs = await fastestLoop(page, () => world.clock.wallNow())
      assert.ok(
        throttledMs >= plainMs,
        `4x CPU throttling calibration failed (plain=${plainMs}ms, throttled=${throttledMs}ms)`,
      )

      const panesBefore = await page.locator(PANE).count()
      const splitStats = await measureFrames(page, async () => {
        await page.keyboard.press("ControlOrMeta+Shift+n")
        await waitFor(
          () => page.locator(PANE).count(),
          (count) => count === panesBefore + 1,
          abort,
          "split-right to add a pane",
        )
      })
      assertWithinBudget("split-right", splitStats)

      const sidebarBefore = await page.locator(WORKSPACE).getAttribute("data-sidebar")
      const sidebarStats = await measureFrames(page, async () => {
        await page.keyboard.press("ControlOrMeta+b")
        await waitFor(
          async () => {
            const ws = page.locator(WORKSPACE)
            if ((await ws.count()) === 0) return null
            return ws.getAttribute("data-sidebar")
          },
          (val) => val !== sidebarBefore,
          abort,
          "sidebar toggle to change data-sidebar",
        )
      })
      assertWithinBudget("sidebar-toggle", sidebarStats)

      const typingText = "the quick brown fox"
      const field = page.locator(`${FOCUSED_PANE} ${FIELD}`).first()
      await field.click()
      const typingStats = await measureFrames(page, async () => {
        await page.keyboard.type(typingText)
        await waitFor(
          async () => ((await field.count()) > 0 ? messageText(field) : ""),
          (val) => val.includes(typingText),
          abort,
          "typed text to reach composer",
        )
      })
      assertWithinBudget("typing", typingStats)

      const overviewStats = await measureFrames(page, async () => {
        await page.keyboard.press("ControlOrMeta+Shift+a")
        await waitFor(
          async () => {
            const ws = page.locator(WORKSPACE)
            if ((await ws.count()) === 0) return null
            return ws.getAttribute("data-content")
          },
          (content) => content === "agents",
          abort,
          "Agents overview to open",
        )
        await page.keyboard.press("Escape")
        await waitFor(
          async () => {
            const ws = page.locator(WORKSPACE)
            if ((await ws.count()) === 0) return null
            return ws.getAttribute("data-content")
          },
          (content) => content === "panes",
          abort,
          "Escape to leave Agents overview",
        )
      })
      assertWithinBudget("overview-open-leave", overviewStats)

      const panesBeforeClose = await page.locator(PANE).count()
      const closeStats = await measureFrames(page, async () => {
        await page.keyboard.press("ControlOrMeta+w")
        await waitFor(
          () => page.locator(PANE).count(),
          (count) => count === panesBeforeClose - 1,
          abort,
          "close pane shortcut to remove a pane",
        )
      })
      assertWithinBudget("close-pane", closeStats)
    } finally {
      await cdp.send("Emulation.setCPUThrottlingRate", { rate: 1 }).catch(() => {})
      await cdp.detach().catch(() => {})
    }

    assert.deepEqual(windowHandle.errors(), [])
  },
)

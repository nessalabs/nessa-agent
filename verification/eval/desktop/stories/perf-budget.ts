import assert from "node:assert/strict"
import type { Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"

const WORKSPACE = "[data-workspace]"
const PANE = "[data-pane-key]"
const FOCUSED_PANE = "[data-pane-key][data-pane-focused]"
const FIELD = 'textarea[aria-label="Message"]'
const FRAME_BUDGET_MS = 50

async function measureFrames(
  page: Page,
  action: () => Promise<void>,
): Promise<{ readonly frames: number; readonly maxDeltaMs: number }> {
  await page.evaluate(() => {
    const w = window as unknown as {
      __perfMonitor?: { active: boolean; stamps: number[] }
    }
    const monitor = { active: true, stamps: [] as number[] }
    w.__perfMonitor = monitor
    const tick = (ts: number) => {
      if (!monitor.active) return
      monitor.stamps.push(ts)
      requestAnimationFrame(tick)
    }
    requestAnimationFrame(tick)
  })
  try {
    await action()
    await page.evaluate(
      () =>
        new Promise<void>((resolve) =>
          requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
        ),
    )
  } finally {
    await page.evaluate(() => {
      const w = window as unknown as {
        __perfMonitor?: { active: boolean; stamps: number[] }
      }
      if (w.__perfMonitor) w.__perfMonitor.active = false
    })
  }
  return page.evaluate(() => {
    const w = window as unknown as {
      __perfMonitor?: { active: boolean; stamps: number[] }
    }
    const stamps = w.__perfMonitor?.stamps ?? []
    let maxDeltaMs = 0
    for (let i = 1; i < stamps.length; i++) {
      const delta = stamps[i] - stamps[i - 1]
      if (delta > maxDeltaMs) maxDeltaMs = delta
    }
    return { frames: stamps.length, maxDeltaMs }
  })
}

async function busyLoop(page: Page): Promise<void> {
  await page.evaluate(() => {
    let sum = 0
    for (let i = 0; i < 6_000_000; i++) sum += (i * 31) % 97
    return sum
  })
}

function assertWithinBudget(
  label: string,
  stats: { readonly frames: number; readonly maxDeltaMs: number },
): void {
  assert.ok(
    stats.frames >= 2 && Number.isFinite(stats.maxDeltaMs),
    `${label}: missing frame samples (${JSON.stringify(stats)})`,
  )
  assert.ok(
    stats.maxDeltaMs <= FRAME_BUDGET_MS,
    `${label}: longest frame ${stats.maxDeltaMs.toFixed(1)}ms exceeded ${FRAME_BUDGET_MS}ms budget`,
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
      const plainStart = world.clock.wallNow()
      await busyLoop(page)
      const plainMs = Math.max(1, world.clock.wallNow() - plainStart)

      await cdp.send("Emulation.setCPUThrottlingRate", { rate: 4 })
      const throttledStart = world.clock.wallNow()
      await busyLoop(page)
      const throttledMs = world.clock.wallNow() - throttledStart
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
          async () => ((await field.count()) > 0 ? field.inputValue() : ""),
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

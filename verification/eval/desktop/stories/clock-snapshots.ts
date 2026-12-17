import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"

const PANE = "[data-pane-key]"
const WORKSPACE = "[data-workspace]"

type ClockCounts = {
  starts: number
  stops: number
  ticks: number
  intervals: number[]
}

export default story(
  {
    rule: "CLOCK-001",
    scenario: "clock-provider-snapshots-and-cleanup",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })
    const sampleUrl = new URL("/desktop.html", baseWindow.page.url()).href
    const page = await baseWindow.page.context().newPage()
    const pageErrors: string[] = []
    const consoleErrors: string[] = []
    page.on("pageerror", (error) => pageErrors.push(error.message))
    page.on("console", (msg) => {
      if (msg.type() === "error" && !msg.text().includes("favicon"))
        consoleErrors.push(msg.text())
    })

    const readCounts = () =>
      page.evaluate(() => {
        const w = window as unknown as { __clockCounts?: ClockCounts }
        return w.__clockCounts
          ? {
              starts: w.__clockCounts.starts,
              stops: w.__clockCounts.stops,
              ticks: w.__clockCounts.ticks,
              intervals: [...w.__clockCounts.intervals],
            }
          : null
      })

    try {
      await page.clock.install({ time: 1_700_000_000_999 })
      await page.addInitScript(() => {
        const w = window as unknown as { __clockCounts?: ClockCounts }
        const counts: ClockCounts = { starts: 0, stops: 0, ticks: 0, intervals: [] }
        w.__clockCounts = counts
        const origSet = window.setTimeout.bind(window)
        const origClear = window.clearTimeout.bind(window)
        const tracked = new Set<number>()
        const clockDelay = (delay: number | undefined) =>
          delay === 1000 || delay === 30_000 || delay === 60_000
        window.setTimeout = ((cb: TimerHandler, delay?: number, ...args: unknown[]) => {
          const isClock = clockDelay(delay) && typeof cb === "function"
          let handle = 0
          const wrapped: TimerHandler =
            isClock && typeof cb === "function"
              ? (...cbArgs: unknown[]) => {
                  tracked.delete(handle)
                  counts.ticks += 1
                  cb(...cbArgs)
                }
              : cb
          handle = origSet(wrapped, delay, ...args)
          if (isClock && delay !== undefined) {
            counts.starts += 1
            counts.intervals.push(delay)
            tracked.add(handle)
          }
          return handle
        }) as typeof window.setTimeout
        window.clearTimeout = ((handle?: number) => {
          if (handle !== undefined && tracked.has(handle)) {
            counts.stops += 1
            tracked.delete(handle)
          }
          origClear(handle)
        }) as typeof window.clearTimeout
      })

      await page.goto(sampleUrl)
      await waitFor(
        () => page.locator(PANE).count(),
        (count) => count >= 1,
        abort,
        "desktop workspace to mount under installed clock",
      )

      const initial = await readCounts()
      assert.ok(
        initial !== null && initial.starts > 0,
        "ClockProvider must start its clock timers",
      )
      assert.equal(initial.ticks, 0, "no tick should publish before interval elapses")

      await page.clock.runFor(500)
      const midBucket = await readCounts()
      assert.ok(midBucket !== null)
      assert.equal(
        midBucket.ticks,
        0,
        "clock snapshot must remain stable within the first interval bucket",
      )

      await page.clock.runFor(30_000)
      const afterTick = await readCounts()
      assert.ok(afterTick !== null)
      assert.ok(
        afterTick.ticks >= 1,
        `ClockProvider must publish ticks after crossing the interval boundary (ticks=${afterTick.ticks})`,
      )

      await page.keyboard.press("ControlOrMeta+Shift+a")
      await waitFor(
        async () => {
          const ws = page.locator(WORKSPACE)
          if ((await ws.count()) === 0) return null
          return ws.getAttribute("data-content")
        },
        (content) => content === "agents",
        abort,
        "Agents overview to mount additional clock subscribers",
      )
      await page.clock.runFor(60_000)
      const beforeLeave = await readCounts()
      assert.ok(beforeLeave !== null)

      await page.keyboard.press("Escape")
      await waitFor(
        async () => {
          const ws = page.locator(WORKSPACE)
          if ((await ws.count()) === 0) return null
          return ws.getAttribute("data-content")
        },
        (content) => content === "panes",
        abort,
        "Agents overview to unmount on Escape",
      )

      const afterLeave = await readCounts()
      assert.ok(afterLeave !== null)
      assert.ok(
        afterLeave.ticks > afterTick.ticks,
        "clock ticks must continue publishing across overview lifecycle",
      )
      assert.ok(
        afterLeave.stops >= beforeLeave.stops,
        "unmounting overview consumers must not leak active clock timers",
      )

      await page.goto("about:blank")
      assert.deepEqual(pageErrors, [])
      assert.deepEqual(consoleErrors, [])
    } finally {
      await page.close()
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)

import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { FRAME_BUDGET_MS, measureFrames, percentile } from "../pages/frame-budget.ts"
import { chatRow } from "../pages/rows.ts"

const PANE = "[data-pane-key]"
const TRANSCRIPT = ".workspace-transcript"
const FIELD = 'textarea[aria-label="Message"]'
const INITIAL_TURNS = 8
const STREAM_CHUNKS = 40
const TYPED_FOLLOW_UP = "follow up while streaming stays responsive"
const LONG_TASK_BUDGET_MS = 250

export default story(
  {
    rule: "PERFBUDGET-002",
    scenario: "composer-typing-stays-responsive-while-transcript-streams",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const conversationId = randomUUID()
    await client.conversation.create({ conversationId, agent: agent.kind })

    for (let turn = 1; turn <= INITIAL_TURNS; turn += 1) {
      await agent.queueTurn({
        steps: [
          {
            do: "text",
            chunks: [
              `History reply ${turn}.\n\n\`\`\`ts\nexport const turn_${turn} = ${turn}\n\`\`\`\n`,
            ],
          },
          { do: "end" },
        ],
      })
      await client.conversation.submit(
        client.conversation.prepare(conversationId, `History prompt ${turn}`),
      )
      await waitFor(
        async () => {
          const view = await client.conversation.read(conversationId)
          return (
            view.messages.length >= turn && view.messages.at(-1)?.status === "completed"
          )
        },
        (done) => done,
        abort,
        `seed turn ${turn} to complete`,
      )
    }

    const windowHandle = await people.owner.window("chromium", { host: "desktop" })
    const { page } = windowHandle
    await page.setViewportSize({ width: 1440, height: 900 })

    const row = chatRow(page, conversationId).first()
    await waitFor(
      () => row.count(),
      (count) => count > 0,
      abort,
      "seeded conversation row to appear in sidebar",
    )
    await row.click()

    await waitFor(
      () => page.locator(TRANSCRIPT).getByText(`History reply ${INITIAL_TURNS}.`).count(),
      (count) => count > 0,
      abort,
      "seeded transcript history to render",
    )

    const panesBefore = await page.locator(PANE).count()
    await page.keyboard.press("ControlOrMeta+Shift+n")
    await waitFor(
      () => page.locator(PANE).count(),
      (count) => count === panesBefore + 1,
      abort,
      "second split pane to open",
    )

    const streamingPane = page
      .locator(PANE)
      .filter({ has: page.locator(TRANSCRIPT) })
      .first()
    const field = streamingPane.locator(FIELD).first()
    await field.click()

    const chunks = Array.from(
      { length: STREAM_CHUNKS },
      (_, index) => `chunk-${index + 1} streaming payload segment. `,
    )
    const finalMarker = `chunk-${STREAM_CHUNKS} streaming payload segment.`
    await agent.queueTurn({
      steps: [
        { do: "text", chunks: chunks.slice(0, 15) },
        {
          do: "tool",
          title: "Inspect src/conversation/ui/transcript.tsx",
          rawInput: { path: "src/conversation/ui/transcript.tsx" },
        },
        { do: "text", chunks: chunks.slice(15) },
        { do: "end" },
      ],
    })

    await client.conversation.submit(
      client.conversation.prepare(conversationId, "Stream a long multi-chunk reply"),
    )

    await waitFor(
      () => streamingPane.locator(TRANSCRIPT).getByText("chunk-1").count(),
      (count) => count > 0,
      abort,
      "streaming reply to begin arriving",
    )

    await page.evaluate(() => {
      const w = window as unknown as {
        __streamInputPerf?: {
          inputDelays: number[]
          longTasks: number[]
          disconnect: () => void
        }
      }
      const inputDelays: number[] = []
      const longTasks: number[] = []
      const observers: PerformanceObserver[] = []
      if (typeof PerformanceObserver !== "undefined") {
        try {
          const eventObserver = new PerformanceObserver((list) => {
            for (const entry of list.getEntries()) {
              if (entry.name === "keydown" || entry.name === "input") {
                const timing = entry as PerformanceEventTiming
                const processing =
                  timing.processingEnd > 0
                    ? timing.processingEnd - timing.startTime
                    : timing.duration
                inputDelays.push(Math.max(0, processing))
              }
            }
          })
          eventObserver.observe({
            type: "event",
            buffered: false,
            durationThreshold: 0,
          } as PerformanceObserverInit)
          observers.push(eventObserver)
        } catch {
          void 0
        }
        try {
          const longTaskObserver = new PerformanceObserver((list) => {
            for (const entry of list.getEntries()) {
              longTasks.push(entry.duration)
            }
          })
          longTaskObserver.observe({ entryTypes: ["longtask"] })
          observers.push(longTaskObserver)
        } catch {
          void 0
        }
      }
      w.__streamInputPerf = {
        inputDelays,
        longTasks,
        disconnect: () => {
          for (const observer of observers) observer.disconnect()
        },
      }
    })

    let frameStats: Awaited<ReturnType<typeof measureFrames>>
    let inputPerf: { readonly inputDelays: number[]; readonly longTasks: number[] }
    try {
      frameStats = await measureFrames(page, async () => {
        await page.keyboard.type(TYPED_FOLLOW_UP, { delay: 10 })
        await waitFor(
          async () => ((await field.count()) > 0 ? field.inputValue() : ""),
          (val) => val === TYPED_FOLLOW_UP,
          abort,
          "all typed characters to reach composer without drops",
        )
      })
    } finally {
      inputPerf = await page.evaluate(() => {
        const w = window as unknown as {
          __streamInputPerf?: {
            inputDelays: number[]
            longTasks: number[]
            disconnect: () => void
          }
        }
        w.__streamInputPerf?.disconnect()
        return {
          inputDelays: w.__streamInputPerf?.inputDelays ?? [],
          longTasks: w.__streamInputPerf?.longTasks ?? [],
        }
      })
    }

    await waitFor(
      () => streamingPane.locator(TRANSCRIPT).getByText(finalMarker).count(),
      (count) => count > 0,
      abort,
      "final streaming chunk to settle in transcript",
    )

    const sortedInputs = [...inputPerf.inputDelays].sort((a, b) => a - b)
    const inputP50 = percentile(sortedInputs, 0.5)
    const inputP95 = percentile(sortedInputs, 0.95)
    const inputMax = sortedInputs.at(-1) ?? 0
    const maxLongTask = inputPerf.longTasks.reduce((max, ms) => Math.max(max, ms), 0)

    console.info(
      `[PERFBUDGET-002] frames=${frameStats.frames} frameP50=${frameStats.p50Ms.toFixed(1)}ms frameP95=${frameStats.p95Ms.toFixed(1)}ms frameMax=${frameStats.maxDeltaMs.toFixed(1)}ms inputEvents=${sortedInputs.length} inputP50=${inputP50.toFixed(1)}ms inputP95=${inputP95.toFixed(1)}ms inputMax=${inputMax.toFixed(1)}ms longTasks=${inputPerf.longTasks.length} maxLongTask=${maxLongTask.toFixed(1)}ms`,
    )

    assert.ok(
      frameStats.frames >= 2 && Number.isFinite(frameStats.p95Ms),
      `missing frame samples (${JSON.stringify(frameStats)})`,
    )
    assert.ok(
      sortedInputs.length >= TYPED_FOLLOW_UP.length,
      `expected at least ${TYPED_FOLLOW_UP.length} input events, got ${sortedInputs.length}`,
    )
    const inputBudgetMs = FRAME_BUDGET_MS * 2
    assert.ok(
      inputP95 <= inputBudgetMs,
      `streaming+typing in-page input p95 ${inputP95.toFixed(1)}ms exceeded ${inputBudgetMs}ms budget (max=${inputMax.toFixed(1)}ms)`,
    )
    assert.ok(
      maxLongTask <= LONG_TASK_BUDGET_MS,
      `streaming+typing longest main-thread task ${maxLongTask.toFixed(1)}ms exceeded ${LONG_TASK_BUDGET_MS}ms budget`,
    )

    assert.deepEqual(windowHandle.errors(), [])
  },
)

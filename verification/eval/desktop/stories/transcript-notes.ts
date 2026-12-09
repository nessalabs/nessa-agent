import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { createChatInWindow, sendAndExpectReply } from "../pages/workspace.ts"

const TRANSCRIPT = ".workspace-transcript"
const MESSAGE = ".workspace-message[data-role]"

export default story(
  {
    rule: "TRNOTES-001",
    scenario: "transcript-long-unbroken-text-wraps-within-column-without-overflow",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const windowHandle = await people.owner.window("chromium", { host: "desktop" })
    const { page } = windowHandle

    await page.setViewportSize({ width: 900, height: 800 })
    await createChatInWindow(
      page,
      client,
      agent,
      "Plan the release.",
      "Here is the plan.",
      abort,
    )

    const longWord = "unbrokenreleaseartifacttoken".repeat(12)
    await sendAndExpectReply(
      page,
      agent,
      `Check ${longWord}`,
      `Confirmed ${longWord}`,
      abort,
    )

    await waitFor(
      () => page.locator(MESSAGE).count(),
      (count) => count === 4,
      abort,
      "all four transcript messages to render",
    )

    const measured = await page.evaluate(
      ([transcriptSel, messageSel]) => {
        const column = document.querySelector(transcriptSel)
        if (!column) return null
        const bounds = column.getBoundingClientRect()
        const rows = Array.from(column.querySelectorAll(messageSel)).map((row) => {
          const box = row.getBoundingClientRect()
          return {
            left: box.left - bounds.left,
            right: bounds.right - box.right,
            width: box.width,
            overflow: row.scrollWidth - row.clientWidth,
          }
        })
        return {
          rows,
          columnOverflow: column.scrollWidth - column.clientWidth,
          pageOverflow: document.documentElement.scrollWidth - window.innerWidth,
        }
      },
      [TRANSCRIPT, MESSAGE],
    )

    assert.ok(measured && measured.rows.length === 4, "measured all four messages")
    for (const row of measured.rows) {
      assert.ok(row.width > 0, "message row has non-zero width")
      assert.ok(
        row.left >= -1 && row.right >= -1,
        `message row stays within transcript column: ${JSON.stringify(row)}`,
      )
      assert.ok(
        row.overflow <= 1,
        `message row does not overflow horizontally (${row.overflow}px)`,
      )
    }
    assert.ok(
      measured.columnOverflow <= 1,
      `transcript column does not scroll sideways (${measured.columnOverflow}px)`,
    )
    assert.ok(
      measured.pageOverflow <= 1,
      `page does not scroll sideways (${measured.pageOverflow}px)`,
    )

    assert.deepEqual(windowHandle.errors(), [])
  },
)

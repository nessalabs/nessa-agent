import assert from "node:assert/strict"
import { mkdtempSync, rmSync } from "node:fs"
import { readFile } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const TRANSCRIPT = ".workspace-transcript"
const PUBLISHED_FILE = "outputs/notes.txt"
const PUBLISHED_NAME = "notes.txt"
const PUBLISHED_BODY = "published file bytes for desktop save verification\n"

export default story(
  {
    rule: "PUBFILES-001",
    scenario: "published-file-card-column-layout-and-exact-download-save",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const windowHandle = await people.owner.window("chromium")
    const { page } = windowHandle

    await page.setViewportSize({ width: 1280, height: 800 })
    const chatId = await createChatInWindow(
      page,
      client,
      agent,
      "open chat for published files",
      "published files chat ready",
      abort,
    )

    const beforeView = await client.calls.sessions.get({ conversationId: chatId })
    const seen = new Set(beforeView.messages.map((message) => message.executionId))
    await agent.queueTurn({
      steps: [
        { do: "write", path: PUBLISHED_FILE, text: PUBLISHED_BODY },
        {
          do: "tool",
          title: "publish_file",
          call: {
            server: "nessa-agents",
            tool: "publish_file",
            arguments: { path: PUBLISHED_FILE },
          },
        },
        { do: "text", chunks: ["Published notes.txt."] },
        { do: "end" },
      ],
    })
    await page.getByRole("textbox", { name: "Message" }).first().fill("publish notes")
    await page.getByRole("button", { name: "Send", exact: true }).first().click()

    await waitFor(
      () => client.calls.sessions.get({ conversationId: chatId }),
      (view) =>
        view.messages.some(
          (message) => !seen.has(message.executionId) && message.status === "completed",
        ),
      abort,
      "published file turn to complete",
    )

    const card = page.locator(`[data-published-file="${PUBLISHED_NAME}"]`).first()
    await waitFor(
      () => card.count(),
      (count) => count > 0,
      abort,
      "published file card to render in transcript",
    )

    const geometry = await page.evaluate(
      ([transcriptSel, cardSel]) => {
        const column = document.querySelector(transcriptSel)
        const cardEl = document.querySelector(cardSel)
        if (!column || !cardEl) return null
        const bounds = column.getBoundingClientRect()
        const box = cardEl.getBoundingClientRect()
        return {
          width: box.width,
          left: box.left - bounds.left,
          right: bounds.right - box.right,
        }
      },
      [TRANSCRIPT, `[data-published-file="${PUBLISHED_NAME}"]`],
    )
    assert.ok(geometry && geometry.width > 0, "published file card measured")
    assert.ok(
      geometry.left >= -0.5 && geometry.right >= -0.5,
      `published file card stays inside transcript column: ${JSON.stringify(geometry)}`,
    )

    const saveButton = page.locator(`button[aria-label="Save ${PUBLISHED_NAME}"]`).first()
    await waitFor(
      () => saveButton.isVisible(),
      (visible) => visible,
      abort,
      "Save button on published file card to be visible",
    )
    const [download] = await Promise.all([
      page.waitForEvent("download"),
      saveButton.click(),
    ])
    assert.equal(download.suggestedFilename(), PUBLISHED_NAME)
    const saved = mkdtempSync(join(tmpdir(), "nessa-eval-download-"))
    const bytes = await (async () => {
      try {
        const savedPath = join(saved, PUBLISHED_NAME)
        await download.saveAs(savedPath)
        return await readFile(savedPath)
      } finally {
        rmSync(saved, { recursive: true, force: true })
      }
    })()
    assert.equal(bytes.toString("utf8"), PUBLISHED_BODY)
    assert.equal(
      await page.locator("a[download]").count(),
      0,
      "no temporary a[download] anchor left in page",
    )

    assert.deepEqual(windowHandle.errors(), [])
  },
)

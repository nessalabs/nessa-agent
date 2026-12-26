import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chatRow } from "../pages/rows.ts"
import { motionSettled } from "../pages/motion.ts"
import { createChatInWindow, openFilePicker } from "../pages/workspace.ts"

const FOCUSED_DOCK = "[data-pane-key][data-pane-focused] .workspace-dock"
const MESSAGE_IMAGES = ".nessa-message-images"
const TINY_PNG = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=",
  "base64",
)

export default story(
  {
    rule: "USERATT-001",
    scenario: "user-attachments-survive-reload-and-fit-across-widths",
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
      "open chat for user attachments",
      "user attachments chat ready",
      abort,
    )

    const dock = page.locator(FOCUSED_DOCK)
    const chooser = await openFilePicker(page, dock)
    await chooser.setFiles([
      {
        name: "meeting-notes.txt",
        mimeType: "text/plain",
        buffer: Buffer.from("meeting notes content\n"),
      },
      { name: "diagram.png", mimeType: "image/png", buffer: TINY_PNG },
    ])

    const tiles = dock.locator(".desktop-composer-image")
    await waitFor(
      () => tiles.count(),
      (count) => count === 2,
      abort,
      "both attachments to stage in composer",
    )

    const beforeView = await client.sessions.get({ sessionId: chatId })
    const seen = new Set(beforeView.messages.map((message) => message.turnId))
    await agent.queueTurn({
      steps: [{ do: "text", chunks: ["Attachments received."] }, { do: "end" }],
    })
    await dock
      .getByRole("textbox", { name: "Message" })
      .first()
      .fill("Inspect this report, please.")
    await dock.getByRole("button", { name: "Send", exact: true }).click()

    await waitFor(
      () => client.sessions.get({ sessionId: chatId }),
      (view) =>
        view.messages.some(
          (message) => !seen.has(message.turnId) && message.status === "completed",
        ),
      abort,
      "attachment turn to complete",
    )

    await waitFor(
      () => page.locator(`${MESSAGE_IMAGES} li`).count(),
      (count) => count === 2,
      abort,
      "both user attachment tiles to render in transcript",
    )

    await page.reload()
    const row = chatRow(page, chatId).first()
    await waitFor(
      () => row.count(),
      (count) => count > 0,
      abort,
      "chat row to appear after reload",
    )
    await row.click()
    await waitFor(
      () => page.locator(`${MESSAGE_IMAGES} li`).count(),
      (count) => count === 2,
      abort,
      "both user attachment tiles to survive reload",
    )

    for (const width of [600, 1280]) {
      await page.setViewportSize({ width, height: 800 })
      await motionSettled(page, abort, `width ${width}: the window to settle`)
      const measured = await page.evaluate((listSel) => {
        const list = document.querySelector(listSel)
        if (!list) return null
        return {
          label: list.getAttribute("aria-label") ?? "",
          tiles: list.querySelectorAll("li").length,
          overflow: list.scrollWidth > list.clientWidth + 1,
          width: list.getBoundingClientRect().width,
        }
      }, MESSAGE_IMAGES)
      assert.ok(
        measured && measured.width > 0,
        `width ${width}: attachment list rendered`,
      )
      assert.equal(measured.tiles, 2)
      assert.equal(measured.label, "2 attachments")
      assert.equal(measured.overflow, false, `width ${width}: attachment list fits`)
    }

    assert.deepEqual(windowHandle.errors(), [])
  },
)

import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { createChatInWindow, openFilePicker } from "../pages/workspace.ts"

const FOCUSED_DOCK = "[data-pane-key][data-pane-focused] .workspace-dock"
const IMAGE_VIEW = "[data-image-view]"
const TINY_PNG = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=",
  "base64",
)

export default story(
  {
    rule: "CHATIMG-002",
    scenario: "held-image-opens",
    needs: ["world.local", "world.window.chromium", "agent.mock", "agent.mock.claude"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("claude")
    const window = await people.owner.window("chromium")
    const page = window.page

    const chatId = await createChatInWindow(
      page,
      client,
      agent,
      "open chat for image view check",
      "image view check ready",
      abort,
    )

    const dock = page.locator(FOCUSED_DOCK)
    const chooser = await openFilePicker(page, dock)
    await chooser.setFiles({
      name: "picked.png",
      mimeType: "image/png",
      buffer: TINY_PNG,
    })
    const staged = dock.locator(".desktop-composer-image img")
    await waitFor(
      () => staged.count(),
      (count) => count === 1,
      abort,
      "composer to stage picked.png",
    )

    const before = await client.calls.sessions.get({ conversationId: chatId })
    const seen = new Set(before.messages.map((message) => message.executionId))
    await agent.queueTurn({ steps: [{ do: "text", chunks: ["looked"] }, { do: "end" }] })
    const promptText = "look at this picture"
    await dock.getByRole("textbox", { name: "Message" }).first().fill(promptText)
    await dock.getByRole("button", { name: "Send", exact: true }).click()

    const settled = await waitFor(
      () => client.calls.sessions.get({ conversationId: chatId }),
      (view) =>
        view.messages.some(
          (message) => !seen.has(message.executionId) && message.status === "completed",
        ),
      abort,
      "image turn to complete",
    )
    const turn = settled.messages.find(
      (message) => !seen.has(message.executionId) && message.status === "completed",
    )
    const [image] = turn?.attachments ?? []
    assert.ok(image, "the turn holds the picked image")

    const bubble = page
      .locator('.workspace-message[data-role="user"]')
      .filter({ hasText: promptText })
    const tile = bubble
      .locator("ul:not([data-local-images])")
      .getByRole("button", { name: /^Open PNG image, / })
    await waitFor(
      () => tile.count(),
      (count) => count === 1,
      abort,
      "held image tile to be a button",
    )
    await tile.click()

    const view = page.locator(IMAGE_VIEW)
    await waitFor(
      async () =>
        (await view.count()) === 1 &&
        ((await view.getAttribute("data-image-view")) ?? "").startsWith("PNG image, ") &&
        (await view
          .locator('[data-slot="file-preview-image"] img')
          .evaluate((img: HTMLImageElement) => img.complete && img.naturalWidth > 0)
          .catch(() => false)),
      (open) => open,
      abort,
      "image view to show the whole picture",
    )
    await waitFor(
      () => view.locator("[data-image-save]").count(),
      (count) => count === 1,
      abort,
      "image view to offer Save for a held image",
    )

    await page.keyboard.press("Escape")
    await waitFor(
      () => view.count(),
      (count) => count === 0,
      abort,
      "Escape to close the image view",
    )
    assert.equal(await tile.count(), 1, "the chat's tile stays after closing")
    assert.deepEqual(window.errors(), [])
  },
)

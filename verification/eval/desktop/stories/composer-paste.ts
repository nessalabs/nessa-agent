import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { createChatInWindow } from "../pages/workspace.ts"
import { messageText } from "../pages/composer.ts"

const FOCUSED_DOCK = "[data-pane-key][data-pane-focused] .workspace-dock"
const TINY_PNG = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=",
  "base64",
)

export default story(
  {
    rule: "PASTE-001",
    scenario: "pasted-screenshot-sent-and-rendered",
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
      "open chat for paste check",
      "paste check ready",
      abort,
    )

    const dock = page.locator(FOCUSED_DOCK)
    const box = dock.locator("[data-composer-field]")
    await box.click()
    await box.evaluate((field, base64) => {
      const bytes = Uint8Array.from(atob(base64), (char) => char.charCodeAt(0))
      const data = new DataTransfer()
      data.items.add(new File([bytes], "screenshot.png", { type: "image/png" }))
      field.dispatchEvent(
        new ClipboardEvent("paste", {
          clipboardData: data,
          bubbles: true,
          cancelable: true,
        }),
      )
    }, TINY_PNG.toString("base64"))

    const tiles = dock.locator(".desktop-composer-images img")
    await waitFor(
      () => tiles.count(),
      (count) => count === 1,
      abort,
      "pasted screenshot to appear as a tile in the composer",
    )
    assert.equal(await messageText(box), "", "pasting a screenshot types no text")

    const beforeView = await client.sessions.get({ sessionId: chatId })
    const seen = new Set(beforeView.messages.map((message) => message.turnId))
    const promptText = "inspect pasted screenshot"
    await agent.queueTurn({
      steps: [
        { do: "text", chunks: ["pasted: ${prompt.images} for ${prompt.text}"] },
        { do: "end" },
      ],
    })
    await box.fill(promptText)
    await dock.getByRole("button", { name: "Send" }).click()

    await waitFor(
      () => tiles.count(),
      (count) => count === 0,
      abort,
      "composer to clear pasted image tile after Send",
    )

    const settledView = await waitFor(
      () => client.sessions.get({ sessionId: chatId }),
      (view) =>
        view.messages.some(
          (message) => !seen.has(message.turnId) && message.status === "completed",
        ),
      abort,
      "pasted message turn to complete",
    )
    const turn = settledView.messages.find(
      (message) => !seen.has(message.turnId) && message.status === "completed",
    )
    assert.ok(turn, "completed turn exists for pasted screenshot")
    const [image, ...more] = turn.attachments ?? []
    assert.ok(image && more.length === 0, "turn carries exactly one image attachment")
    assert.equal(image.mediaType, "image/png")
    assert.equal(image.size, TINY_PNG.length)

    const expected = `pasted: ${image.mediaType} ${image.size} bytes for ${promptText}`
    const said = (turn.parts ?? [])
      .map((part) => part.text ?? "")
      .join("")
      .trim()
    assert.equal(said, expected)

    await waitFor(
      () => page.getByText(expected).count(),
      (count) => count > 0,
      abort,
      "agent reply naming pasted image to show in window",
    )

    const bubble = page
      .locator('.workspace-message[data-role="user"]')
      .filter({ hasText: promptText })
    await waitFor(
      () =>
        bubble
          .locator('ul[aria-label="1 attachment"]:not([data-local-images]) img')
          .count(),
      (count) => count === 1,
      abort,
      "sent user message to draw persisted image attachment",
    )

    assert.deepEqual(window.errors(), [])
  },
)

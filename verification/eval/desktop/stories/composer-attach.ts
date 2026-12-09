import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const FOCUSED_DOCK = "[data-pane-key][data-pane-focused] .workspace-dock"
const TINY_PNG = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=",
  "base64",
)

function escapeRegExp(text: string): string {
  return text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")
}

export default story(
  {
    rule: "ATTACH-001",
    scenario: "pick-files-send-and-attachment-only-turn",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const window = await people.owner.window("chromium")
    const page = window.page

    const chatId = await createChatInWindow(
      page,
      client,
      agent,
      "open chat for attach check",
      "attach check ready",
      abort,
    )

    const dock = page.locator(FOCUSED_DOCK)
    const pickFiles = async () => {
      const attachButton = dock.getByRole("button", { name: "Attach files", exact: true })
      const [chooser] = await Promise.all([
        page.waitForEvent("filechooser"),
        attachButton.click(),
      ])
      return chooser
    }

    const notes = Buffer.from("notes for attach check\n")
    const chooser = await pickFiles()
    assert.equal(chooser.isMultiple(), true, "file picker accepts multiple files")
    await chooser.setFiles([
      { name: "notes.txt", mimeType: "text/plain", buffer: notes },
      { name: "picked.png", mimeType: "image/png", buffer: TINY_PNG },
    ])

    const tiles = dock.locator(".desktop-composer-image")
    const fileTile = tiles.filter({ hasText: "notes.txt" })
    await waitFor(
      async () =>
        (await tiles.count()) === 2 &&
        (await fileTile.count()) === 1 &&
        (await fileTile.getAttribute("data-kind")) === "file" &&
        (await fileTile.locator("img").count()) === 0 &&
        (await tiles.locator("img").count()) === 1,
      (ready) => ready,
      abort,
      "composer to stage notes.txt as file and picked.png as image",
    )

    const beforeView = await client.conversation.read(chatId)
    const seen = new Set(beforeView.messages.map((message) => message.executionId))
    const promptText = "inspect attached image and notes"
    await agent.queueTurn({
      steps: [
        {
          do: "text",
          chunks: ["attached: ${prompt.images} and ${prompt.files} for ${prompt.text}"],
        },
        { do: "end" },
      ],
    })
    await dock.getByRole("textbox", { name: "Message" }).first().fill(promptText)
    await dock.getByRole("button", { name: "Send", exact: true }).click()

    await waitFor(
      () => tiles.count(),
      (count) => count === 0,
      abort,
      "composer to clear staged attachments on Send",
    )

    const settledView = await waitFor(
      () => client.conversation.read(chatId),
      (view) =>
        view.messages.some(
          (message) => !seen.has(message.executionId) && message.status === "completed",
        ),
      abort,
      "attached message turn to complete",
    )
    const turn = settledView.messages.find(
      (message) => !seen.has(message.executionId) && message.status === "completed",
    )
    assert.ok(turn, "completed turn exists for attached files")
    const [image, ...moreImages] = turn.attachments ?? []
    const [upload, ...moreUploads] = turn.uploads ?? []
    assert.ok(
      image && moreImages.length === 0 && image.mimeType === "image/png",
      "turn carries one PNG image attachment",
    )
    assert.ok(
      upload &&
        moreUploads.length === 0 &&
        upload.name === "notes.txt" &&
        upload.mimeType === "text/plain" &&
        upload.size === notes.length,
      "turn carries one notes.txt upload",
    )

    const said = (turn.parts ?? []).map((part) => part.text ?? "").join("")
    const placed = new RegExp(
      `^${escapeRegExp(`attached: ${image.mimeType} ${image.size} bytes and `)}nessa\\\\?-[0-9a-f]{64}\\\\?-notes\\\\?\\.txt = ${escapeRegExp(JSON.stringify(notes.toString("utf8")))}${escapeRegExp(` for ${promptText}`)}$`,
    )
    assert.match(said, placed, `agent reply includes image and file bytes: ${said}`)

    const bubble = page
      .locator('.workspace-message[data-role="user"]')
      .filter({ hasText: promptText })
    const held = bubble.locator('ul[aria-label="2 attachments"]:not([data-local-images])')
    await waitFor(
      async () =>
        (await held.locator("img").count()) === 1 &&
        (await held.filter({ hasText: "notes.txt" }).count()) === 1,
      (shown) => shown,
      abort,
      "sent message bubble to render held image and notes.txt",
    )

    const fileOnlyChooser = await pickFiles()
    const fileOnlyName = "attachment-only.txt"
    await fileOnlyChooser.setFiles({
      name: fileOnlyName,
      mimeType: "text/plain",
      buffer: Buffer.from(fileOnlyName),
    })
    await waitFor(
      () => tiles.getByText(fileOnlyName, { exact: true }).count(),
      (count) => count === 1,
      abort,
      `composer to stage ${fileOnlyName}`,
    )

    const preFileOnly = await client.conversation.read(chatId)
    const prior = new Set(preFileOnly.messages.map((message) => message.executionId))
    await agent.queueTurn({
      steps: [{ do: "text", chunks: ["file-only received"] }, { do: "end" }],
    })
    await dock.getByRole("textbox", { name: "Message" }).first().fill("   ")
    await dock.getByRole("button", { name: "Send", exact: true }).click()

    const fileOnlyView = await waitFor(
      () => client.conversation.read(chatId),
      (view) =>
        view.messages.some(
          (message) => !prior.has(message.executionId) && message.status === "completed",
        ),
      abort,
      "attachment-only turn to complete",
    )
    const completed = fileOnlyView.messages.find(
      (message) => !prior.has(message.executionId) && message.status === "completed",
    )
    assert.ok(completed, "attachment-only turn completed")
    assert.equal(completed.userText, "")
    assert.equal(completed.uploads?.length, 1)
    assert.equal(completed.uploads?.[0]?.name, fileOnlyName)
    assert.equal(await tiles.count(), 0, "composer cleared attachment-only tile")

    const sourceFile = page
      .locator('ul[aria-label="1 attachment"]:not([data-local-images])')
      .getByText(fileOnlyName, { exact: true })
    const fileInTranscript = page
      .locator('.workspace-message[data-role="user"]')
      .filter({ has: sourceFile })
    await waitFor(
      () => fileInTranscript.count(),
      (count) => count === 1,
      abort,
      "source-backed user message to show attachment-only file",
    )

    assert.deepEqual(window.errors(), [])
  },
)

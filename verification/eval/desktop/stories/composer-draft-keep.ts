import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { messageText } from "../pages/composer.ts"
import { chatRow } from "../pages/rows.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const FOCUSED_DOCK = "[data-pane-key][data-pane-focused] .workspace-dock"
const TINY_PNG =
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII="
const WORDS = "Half a thought I will finish later"
const NEW_IDEA = "An idea for a chat that has not started"

export default story(
  {
    rule: "DRAFTKEEP-001",
    scenario: "drafts-come-back-after-a-reload",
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
      "open chat for the kept draft check",
      "kept draft check ready",
      abort,
    )

    const dock = page.locator(FOCUSED_DOCK)
    const field = dock.locator("[data-composer-field]")
    const tiles = dock.locator(".desktop-composer-images img")
    const shows = (words: string, why: string) =>
      waitFor(
        async () => ((await field.count()) === 1 ? messageText(field) : null),
        (text) => text === words,
        abort,
        why,
      )
    const kept = () =>
      page.evaluate(
        () =>
          new Promise<string[]>((resolve, reject) => {
            const asked = indexedDB.open("nessa.desktop.composer-drafts", 1)
            asked.onerror = () => reject(asked.error)
            asked.onsuccess = () => {
              const db = asked.result
              const read = db.transaction("drafts").objectStore("drafts").getAll()
              read.onerror = () => reject(read.error)
              read.onsuccess = () => {
                db.close()
                resolve(read.result.map((draft: { text: string }) => draft.text))
              }
            }
          }),
      )
    const onDisk = (words: readonly string[], why: string) =>
      waitFor(
        kept,
        (texts) =>
          JSON.stringify([...texts].sort()) === JSON.stringify([...words].sort()),
        abort,
        why,
      )

    await field.click()
    await field.evaluate((element, base64) => {
      const bytes = Uint8Array.from(atob(base64), (char) => char.charCodeAt(0))
      const data = new DataTransfer()
      data.items.add(new File([bytes], "sketch.png", { type: "image/png" }))
      element.dispatchEvent(
        new ClipboardEvent("paste", {
          clipboardData: data,
          bubbles: true,
          cancelable: true,
        }),
      )
    }, TINY_PNG)
    await waitFor(
      () => tiles.count(),
      (count) => count === 1,
      abort,
      "the pasted picture to stand in the composer",
    )
    await field.fill(WORDS)
    await onDisk([WORDS], "the draft to be kept on this device")

    await page
      .getByRole("button", { name: /^New chat/ })
      .first()
      .click()
    await shows("", "a new chat with an empty composer")
    await field.fill(NEW_IDEA)
    await onDisk([WORDS, NEW_IDEA], "both drafts to be kept on this device")

    await page.reload()
    await chatRow(page, chatId).first().click()
    await shows(WORDS, "the chat's draft to come back after the reload")
    await waitFor(
      () => tiles.first().evaluate((image) => (image as HTMLImageElement).naturalWidth),
      (width) => width === 1,
      abort,
      "the picture to come back with its bytes",
    )
    await page
      .getByRole("button", { name: /^New chat/ })
      .first()
      .click()
    await shows(NEW_IDEA, "New chat to open the draft that was not started")

    await chatRow(page, chatId).first().click()
    await shows(WORDS, "the chat's draft to stay with its chat")
    await agent.queueTurn({
      steps: [
        { do: "text", chunks: ["got ${prompt.images} with ${prompt.text}"] },
        { do: "end" },
      ],
    })
    await dock.getByRole("button", { name: "Send" }).click()
    const view = await waitFor(
      () => client.sessions.get({ sessionId: chatId }),
      (read) =>
        read.messages.some(
          (turn) => turn.userText === WORDS && turn.status === "completed",
        ),
      abort,
      "the kept draft to be answered",
    )
    const turn = view.messages.find((each) => each.userText === WORDS)
    const answer = (turn?.parts ?? []).map((part) => part.text ?? "").join("")
    assert.ok(
      answer.includes("image/png") && answer.includes(WORDS),
      `the agent gets the kept picture and words: ${answer}`,
    )
    await onDisk([NEW_IDEA], "the sent draft to leave this device")

    await page.reload()
    await chatRow(page, chatId).first().click()
    await waitFor(
      () => page.getByText("got ").count(),
      (count) => count > 0,
      abort,
      "the answer to show after the second reload",
    )
    await shows("", "the sent text to stay out of the composer")
    assert.equal(
      await page.locator(`${FOCUSED_DOCK} .workspace-unsent, [data-unsent]`).count(),
      0,
      "nothing is shown as unsent",
    )
    assert.deepEqual(window.errors(), [], "window errors")
  },
)

import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { messageText } from "../pages/composer.ts"
import { chatRow } from "../pages/rows.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const FOCUSED_DOCK = "[data-pane-key][data-pane-focused] .workspace-dock"
const TINY_PNG =
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII="
const WORDS = "Look at the sketch and the notes"
const ROOM_FOR_A_FILE = 1_000

export default story(
  {
    rule: "DRAFTKEEP-004",
    scenario: "file-that-did-not-fit",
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
      "open chat for the lost file check",
      "lost file check ready",
      abort,
    )
    const dock = page.locator(FOCUSED_DOCK)
    const field = dock.locator("[data-composer-field]")
    const files = dock.locator(".desktop-composer-image")
    const send = dock.getByRole("button", { name: "Send" })

    await page.evaluate((room) => {
      const put = IDBObjectStore.prototype.put
      IDBObjectStore.prototype.put = function (value, key) {
        const asked = put.call(this, value, key)
        if (this.name === "files" && (value as Blob).size > room) this.transaction.abort()
        return asked
      }
    }, ROOM_FOR_A_FILE)
    await field.click()
    await field.evaluate(
      (element, [base64, size]) => {
        const bytes = Uint8Array.from(atob(base64), (char) => char.charCodeAt(0))
        const data = new DataTransfer()
        data.items.add(new File([bytes], "sketch.png", { type: "image/png" }))
        data.items.add(new File(["n".repeat(size)], "notes.txt", { type: "text/plain" }))
        element.dispatchEvent(
          new ClipboardEvent("paste", {
            clipboardData: data,
            bubbles: true,
            cancelable: true,
          }),
        )
      },
      [TINY_PNG, ROOM_FOR_A_FILE * 5] as const,
    )
    await waitFor(
      () => files.count(),
      (count) => count === 2,
      abort,
      "both files to stand in the composer",
    )
    await field.fill(WORDS)
    await waitFor(
      () =>
        page.evaluate(
          () =>
            new Promise<{ texts: string[]; files: number }>((resolve, reject) => {
              const asked = indexedDB.open("nessa.desktop.composer-drafts", 1)
              asked.onerror = () => reject(asked.error)
              asked.onsuccess = () => {
                const read = asked.result.transaction(["drafts", "files"])
                const drafts = read.objectStore("drafts").getAll()
                const count = read.objectStore("files").count()
                read.onabort = () => reject(read.error)
                read.oncomplete = () => {
                  asked.result.close()
                  resolve({
                    texts: drafts.result.map((draft: { text: string }) => draft.text),
                    files: count.result,
                  })
                }
              }
            }),
        ),
      (kept) => kept.texts.join() === WORDS && kept.files === 1,
      abort,
      "the words and the one file that fits to be kept",
    )

    await page.reload()
    await chatRow(page, chatId).first().click()
    await waitFor(
      async () => ((await field.count()) === 1 ? messageText(field) : null),
      (text) => text === WORDS,
      abort,
      "the words to come back without the file",
    )
    assert.equal(await files.count(), 2, "both files are still named")
    assert.equal(
      await dock
        .locator(".desktop-composer-image[data-lost]")
        .getByRole("button")
        .getAttribute("aria-label"),
      "Remove notes.txt",
      "only the file that did not fit is lost",
    )
    assert.equal(await send.isDisabled(), true, "the draft is not sent without its file")
    assert.equal(
      await send.getAttribute("aria-description"),
      "notes.txt was not kept on this device. Remove it or attach it again.",
      "Send says why",
    )

    await dock.getByRole("button", { name: "Remove notes.txt" }).click()
    await agent.queueTurn({
      steps: [
        { do: "text", chunks: ["got ${prompt.images} with ${prompt.text}"] },
        { do: "end" },
      ],
    })
    await send.click()
    const view = await waitFor(
      () => client.sessions.get({ sessionId: chatId }),
      (read) =>
        read.messages.some(
          (turn) => turn.userText === WORDS && turn.status === "completed",
        ),
      abort,
      "the draft to be answered once the lost file is removed",
    )
    const turn = view.messages.find((each) => each.userText === WORDS)
    assert.ok(
      (turn?.parts ?? []).some((part) => part.text?.includes("image/png")),
      "the agent gets the picture that was kept",
    )
    assert.deepEqual(window.errors(), [], "window errors")
  },
)

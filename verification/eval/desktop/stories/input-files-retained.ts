import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chatRow } from "../pages/rows.ts"
import { openFilePicker } from "../pages/workspace.ts"

const FOCUSED_PANE = "[data-pane-key][data-pane-focused]"
const FIELD = 'textarea[aria-label="Message"]'
const ATTACHMENT_CHIP = ".desktop-composer-image"
const TRANSCRIPT = ".workspace-transcript"

export default story(
  {
    rule: "INPUTFILES-001",
    scenario: "input-files-pdf-zip-txt-retained-across-reload",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const windowHandle = await people.owner.window("chromium", { host: "desktop" })
    const { page } = windowHandle

    const raceAbort = <T>(promise: Promise<T>): Promise<T> => {
      if (abort.aborted) {
        void promise.catch(() => undefined)
        return Promise.reject(abort.reason)
      }
      return new Promise<T>((resolve, reject) => {
        const onAbort = () => {
          void promise.catch(() => undefined)
          reject(abort.reason)
        }
        abort.addEventListener("abort", onAbort, { once: true })
        promise.then(
          (value) => {
            abort.removeEventListener("abort", onAbort)
            resolve(value)
          },
          (error) => {
            abort.removeEventListener("abort", onAbort)
            reject(error)
          },
        )
      })
    }

    await page.keyboard.press("ControlOrMeta+n")
    const focused = page.locator(FOCUSED_PANE)
    const field = focused.locator(FIELD)
    await waitFor(
      () => field.isVisible(),
      (visible) => visible,
      abort,
      "composer field to be visible for input file uploads",
    )

    const files = [
      {
        name: "release-brief.pdf",
        mimeType: "application/pdf",
        buffer: Buffer.from("%PDF-1.4\n%eval\n"),
      },
      {
        name: "bundle-artifacts.zip",
        mimeType: "application/zip",
        buffer: Buffer.from("PK\x05\x06" + "\0".repeat(18), "binary"),
      },
      {
        name: "notes.txt",
        mimeType: "text/plain",
        buffer: Buffer.from("plain text input file\n"),
      },
    ]

    await agent.queueTurn({
      steps: [{ do: "text", chunks: ["input files received"] }, { do: "end" }],
    })

    const chooser = await raceAbort(openFilePicker(page, focused))
    await chooser.setFiles(files)

    for (const file of files) {
      await waitFor(
        () =>
          focused.locator(ATTACHMENT_CHIP).getByText(file.name, { exact: true }).count(),
        (count) => count === 1,
        abort,
        `attachment chip for ${file.name} to appear`,
      )
    }

    await field.fill("Review the uploaded PDF, ZIP, and text files.")
    await focused.getByRole("button", { name: "Send" }).click()

    let chatId = ""
    await waitFor(
      async () => {
        const listed = await client.calls.sessions.list()
        for (const item of listed.conversations) {
          const view = await client.calls.sessions.get({
            conversationId: item.conversationId,
          })
          if (
            view.messages.at(-1)?.status === "completed" &&
            JSON.stringify(view.messages).includes("input files received")
          ) {
            chatId = item.conversationId
            return true
          }
        }
        return false
      },
      (done) => done,
      abort,
      "uploaded input files turn to complete on gateway",
    )

    const saved = await client.calls.sessions.get({ conversationId: chatId })
    const savedJson = JSON.stringify(saved.messages)
    for (const file of files) {
      assert.ok(
        savedJson.includes(file.name),
        `gateway conversation view must retain ${file.name}`,
      )
      await waitFor(
        () => page.locator(TRANSCRIPT).getByText(file.name).count(),
        (count) => count >= 1,
        abort,
        `transcript to display ${file.name}`,
      )
    }

    await page.reload()
    const row = chatRow(page, chatId).first()
    await waitFor(
      () => row.count(),
      (count) => count > 0,
      abort,
      "uploaded files chat row to reappear after reload",
    )
    await row.click()
    for (const file of files) {
      await waitFor(
        () => page.locator(TRANSCRIPT).getByText(file.name).count(),
        (count) => count >= 1,
        abort,
        `transcript to retain ${file.name} after reload`,
      )
    }

    assert.deepEqual(windowHandle.errors(), [])
  },
)

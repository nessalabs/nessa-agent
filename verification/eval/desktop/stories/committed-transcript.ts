import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chatRow } from "../pages/rows.ts"
import { createChatInWindow, sendAndExpectReply } from "../pages/workspace.ts"

const MESSAGE = ".workspace-message[data-role]"
const HISTORY_EXTENT = "[data-history-extent]"

export default story(
  {
    rule: "COMMITTR-001",
    scenario: "committed-transcript-turns-order-and-reload-persistence",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const windowHandle = await people.owner.window("chromium", { host: "desktop" })
    const { page } = windowHandle

    await page.setViewportSize({ width: 1280, height: 800 })
    const chatId = await createChatInWindow(
      page,
      client,
      agent,
      "committed first prompt",
      "committed first reply",
      abort,
    )
    await sendAndExpectReply(
      page,
      agent,
      "committed second prompt",
      "committed second reply",
      abort,
    )

    const readTurns = () =>
      page.evaluate(
        (msgSel) =>
          Array.from(document.querySelectorAll(msgSel)).map((el) => ({
            role: el.getAttribute("data-role") ?? "",
            text: (el.textContent ?? "").replace(/\s+/g, " ").trim(),
          })),
        MESSAGE,
      )

    const beforeReload = await readTurns()
    assert.equal(beforeReload.length, 4, "two user prompts and two agent replies drawn")
    assert.equal(beforeReload[0].role, "user")
    assert.ok(beforeReload[0].text.includes("committed first prompt"))
    assert.equal(beforeReload[1].role, "agent")
    assert.ok(beforeReload[1].text.includes("committed first reply"))
    assert.equal(beforeReload[2].role, "user")
    assert.ok(beforeReload[2].text.includes("committed second prompt"))
    assert.equal(beforeReload[3].role, "agent")
    assert.ok(beforeReload[3].text.includes("committed second reply"))
    assert.equal(
      await page.locator(HISTORY_EXTENT).count(),
      0,
      "complete committed transcript shows no unconfirmed/omitted history notice",
    )

    await waitFor(
      async () => {
        const view = await client.calls.sessions.get({ conversationId: chatId })
        return (
          view.messages.length >= 2 &&
          view.messages.at(-1)?.status === "completed" &&
          JSON.stringify(view.messages).includes("committed second reply")
        )
      },
      (settled) => settled,
      abort,
      "second turn to complete on gateway before reload",
    )

    await page.reload()
    const row = chatRow(page, chatId).first()
    await waitFor(
      () => row.count(),
      (count) => count > 0,
      abort,
      "committed chat row to appear after reload",
    )
    await row.click()
    await waitFor(
      () => page.getByText("committed second reply").count(),
      (count) => count > 0,
      abort,
      "committed transcript to render after reload",
    )

    const afterReload = await readTurns()
    assert.equal(afterReload.length, 4, "all four committed turns persist across reload")
    assert.ok(afterReload[0].text.includes("committed first prompt"))
    assert.ok(afterReload[3].text.includes("committed second reply"))

    assert.deepEqual(windowHandle.errors(), [])
  },
)

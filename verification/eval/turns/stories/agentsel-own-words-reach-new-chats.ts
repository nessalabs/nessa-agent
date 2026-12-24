import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chat, openChat } from "../pages/chat.ts"
import {
  STEP_MS,
  replyText,
  seedConversation,
  sendFromDock,
  waitForTurn,
} from "../turns.ts"

export default story(
  {
    rule: "AGENTSEL-009",
    scenario: "own-words-reach-new-chats",
    needs: ["world.local", "agent.mock", "agent.mock.claude", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const claude = world.agent("claude")
    const { conversationId: mainId } = await seedConversation(
      client,
      (turn) => claude.queueTurn(turn),
      "claude",
      "seed pre-existing chat before style change",
      abort,
    )

    const marker = "Eval style marker: answer in one line."
    const window = await people.owner.window("chromium")
    try {
      await openChat(window.page, mainId)

      await window.page
        .locator(".workspace-sidebar nav")
        .getByText("Conversations", { exact: true })
        .first()
        .hover({ timeout: STEP_MS })
      await window.page
        .locator('[data-channel-settings-open="gateway-conversations"]')
        .click({ timeout: STEP_MS })

      const dialog = window.page.locator("[data-channel-settings]")
      await dialog.waitFor({ state: "visible", timeout: STEP_MS })
      await dialog
        .locator('[data-channel-settings-tab="talk"]')
        .click({ timeout: STEP_MS })

      const control = dialog.locator('[data-reply-style="nessa"]')
      const threads = control.locator('[data-reply-style-role="thread"]')
      const trigger = threads.locator("[data-choice-trigger]:enabled")
      await trigger.waitFor({ state: "visible", timeout: STEP_MS })
      assert.equal(await control.locator('[data-reply-style-view="thread"]').count(), 0)

      const writer = window.page.locator('[data-reply-style-writer="thread"]')
      const field = writer.locator('[data-reply-style-text="thread"]')
      const pickCustom = async () => {
        const option = window.page
          .locator('[role="menuitemradio"][data-value="custom"]')
          .first()
        for (let attempt = 0; attempt < 3; attempt += 1) {
          if ((await writer.count()) > 0) return
          if ((await option.count()) === 0) {
            await trigger.click({ timeout: STEP_MS })
          }
          try {
            await option.click({ timeout: 5_000 })
            return
          } catch (error) {
            if ((await writer.count()) > 0) return
            if (attempt === 2) throw error
          }
        }
      }
      await pickCustom()
      await writer.waitFor({ state: "visible", timeout: STEP_MS })
      await waitFor(
        async () =>
          (await field.count()) > 0
            ? await field
                .evaluate(
                  (node) => node === node.ownerDocument.activeElement,
                  undefined,
                  { timeout: 1_000 },
                )
                .catch(() => false)
            : false,
        (focused) => focused,
        abort,
        "style writer field to receive focus",
      )
      await window.page.keyboard.type("Never saved.")
      await window.page.keyboard.press("Escape")
      await writer.waitFor({ state: "detached", timeout: STEP_MS })
      await waitFor(
        async () =>
          (await trigger.count()) > 0
            ? await trigger
                .evaluate(
                  (node) => node === node.ownerDocument.activeElement,
                  undefined,
                  { timeout: 1_000 },
                )
                .catch(() => false)
            : false,
        (focused) => focused,
        abort,
        "focus to return to Threads choice trigger after Escape",
      )
      assert.equal((await client.calls.projects.getReplyStyle()).nessa.thread, undefined)

      await pickCustom()
      await writer.waitFor({ state: "visible", timeout: STEP_MS })
      await field.fill(`  ${marker}  `)
      assert.notEqual(
        (await client.calls.projects.getReplyStyle()).nessa.thread?.mode,
        "custom",
      )

      await writer.locator('[data-reply-style-save="thread"]').click({ timeout: STEP_MS })
      await writer.waitFor({ state: "detached", timeout: STEP_MS })
      await waitFor(
        () => client.calls.projects.getReplyStyle(),
        (read) =>
          read.effective.thread.mode === "custom" &&
          read.effective.thread.text === marker,
        abort,
        "gateway to save trimmed Threads custom style",
      )
      await waitFor(
        async () =>
          (await trigger.count()) > 0 ? await trigger.getAttribute("data-choice") : null,
        (choice) => choice === "custom",
        abort,
        "Threads trigger to reflect custom choice",
      )

      const viewButton = control.locator('[data-reply-style-view="thread"]')
      await viewButton.focus({ timeout: STEP_MS })
      await window.page.keyboard.press("Enter")
      await writer.waitFor({ state: "visible", timeout: STEP_MS })
      assert.equal(await field.inputValue({ timeout: STEP_MS }), marker)
      await window.page.keyboard.press("Escape")
      await writer.waitFor({ state: "detached", timeout: STEP_MS })
      await waitFor(
        async () =>
          (await viewButton.count()) > 0
            ? await viewButton
                .evaluate(
                  (node) => node === node.ownerDocument.activeElement,
                  undefined,
                  { timeout: 1_000 },
                )
                .catch(() => false)
            : false,
        (focused) => focused,
        abort,
        "focus to return to View button after Escape",
      )

      for (let tries = 0; tries < 3 && (await dialog.count()) > 0; tries += 1) {
        await window.page.keyboard.press("Escape")
        await dialog.waitFor({ state: "detached", timeout: 2_000 }).catch(() => {})
      }
      if ((await dialog.count()) > 0) {
        await dialog.getByRole("button", { name: "Close" }).click({ timeout: STEP_MS })
        await dialog.waitFor({ state: "detached", timeout: STEP_MS })
      }

      const beforeIds = new Set(
        (await client.calls.sessions.list()).conversations.map(
          (each) => each.conversationId,
        ),
      )
      await claude.queueTurn({
        steps: [
          { do: "text", chunks: ["System prompt: ", "${session.systemPrompt}"] },
          { do: "end" },
        ],
      })
      const styledPrompt = "new chat after style save"
      await window.page.keyboard.press("ControlOrMeta+n")
      const home = window.page.locator(`${chat.focusedPane} ${chat.paneHome}`)
      const homeField = home.getByRole("textbox", { name: "Message" })
      await homeField.waitFor({ state: "visible", timeout: STEP_MS })
      await homeField.fill(styledPrompt)
      await home.getByRole("button", { name: "Send" }).click({ timeout: STEP_MS })

      const newChatId = await waitFor(
        async () => {
          const { conversations } = await client.calls.sessions.list()
          return conversations.find((each) => !beforeIds.has(each.conversationId))
            ?.conversationId
        },
        (id) => id !== undefined,
        abort,
        "new styled conversation to appear in list",
      )
      assert.ok(newChatId)
      const { turn: newTurn } = await waitForTurn(
        client,
        newChatId,
        new Set(),
        styledPrompt,
        abort,
        "styled new chat turn to complete",
      )
      assert.equal(newTurn.status, "completed")
      const newReply = replyText(newTurn)
      assert.ok(newReply.includes(marker))
      assert.equal(newReply.includes("How to write to the person:"), false)

      const dock = await openChat(window.page, mainId)
      await claude.queueTurn({
        steps: [
          { do: "text", chunks: ["System prompt: ", "${session.systemPrompt}"] },
          { do: "end" },
        ],
      })
      const existingPrompt = "existing chat keeps original plain style"
      const seenExisting = await sendFromDock(client, mainId, dock, existingPrompt)
      const { turn: existingTurn } = await waitForTurn(
        client,
        mainId,
        seenExisting,
        existingPrompt,
        abort,
        "existing chat turn to complete with original plain style",
      )
      assert.equal(existingTurn.status, "completed")
      const existingReply = replyText(existingTurn)
      assert.equal(existingReply.includes(marker), false)
      assert.ok(existingReply.includes("How to write to the person:"))

      const cleared = await client.calls.projects.setReplyStyle({
        role: "thread",
        mode: "default",
      })
      assert.equal(cleared.nessa.thread, undefined)
      assert.equal(cleared.effective.thread.mode, "plain")
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)

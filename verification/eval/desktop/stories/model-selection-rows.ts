import assert from "node:assert/strict"
import type { ConversationExpectedSelection, ConversationView } from "@nessa/client"
import type { Locator } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chat, openChat, pickModel } from "../../turns/pages/chat.ts"
import { seedConversation, STEP_MS } from "../../turns/turns.ts"

async function visibleRow(row: Locator) {
  await row.waitFor({ state: "visible", timeout: STEP_MS })
  const size = await row.evaluate((element) => {
    const { width, height } = element.getBoundingClientRect()
    return { width, height, overflow: element.scrollWidth - element.clientWidth }
  })
  assert.ok(size.width > 0 && size.height > 0 && size.overflow <= 1, JSON.stringify(size))
  return size
}

export default story(
  {
    rule: "MODEL-080",
    scenario: "selection-rows-and-dividers",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.webkit"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const codex = world.agent("codex")
    const catalog = (await client.agents.list()).agents.find(
      (agent) => agent.agent === "codex",
    )
    assert.ok(catalog)
    for (const engine of ["chromium", "webkit"] as const) {
      const { conversationId, firstTurn } = await seedConversation(
        client,
        (turn) => codex.queueTurn(turn),
        "codex",
        `Choose a model in ${engine}`,
        abort,
      )
      const view: ConversationView = await client.conversation.read(conversationId)
      type ListedModel = { modelId: string; displayName: string }
      const current: ListedModel | undefined = catalog.models.find(
        (model) => model.modelId === view.model,
      )
      const target: ListedModel | undefined = catalog.models.find(
        (model) => model.modelId !== view.model,
      )
      assert.ok(current && target)
      const to: ConversationExpectedSelection = { agent: "codex", model: current.modelId }
      const afterExecutionId = firstTurn.executionId
      const atMs = view.serverNowMs
      const handoffs: ConversationView["handoffs"] = [
        { handoffId: "fork", kind: "fork", atMs, omittedTurns: 1 },
        {
          handoffId: "switch",
          kind: "switch",
          atMs,
          afterExecutionId,
          from: { agent: "codex", model: target.modelId },
          to,
        },
        { handoffId: "restart", kind: "restart", atMs, afterExecutionId, to },
      ]
      const window = await people.owner.window(engine)
      const page = window.page
      try {
        const sent: unknown[] = []
        const messages: { executionId: string; text: string }[] = []
        let teamModel: string | undefined
        const teamId = "group-rows"
        let frames = 0
        const sentAfter: number[] = []
        await page.routeWebSocket(/\/session(?:\?|$)/, (socket) => {
          const server = socket.connectToServer()
          socket.onMessage((raw) => {
            const frame = JSON.parse(String(raw))
            if (
              teamModel &&
              frame.method === "profile.list" &&
              frame.params.conversationId === conversationId
            ) {
              const profileId = "pf_aaaaaaaaaa"
              socket.send(
                JSON.stringify({
                  type: "res",
                  id: frame.id,
                  ok: true,
                  payload: {
                    revision: teamModel === current.modelId ? 1 : 2,
                    conversationProfileId: profileId,
                    profiles: [
                      {
                        profileId,
                        ownerId: teamId,
                        name: "Review",
                        agent: "codex",
                        model: teamModel,
                        approvalMode: "ask",
                        connectorIds: [],
                        boundConversations: 1,
                      },
                    ],
                  },
                }),
              )
              return
            }
            if (
              frame.method === "conversation.send" ||
              frame.method === "conversation.steer"
            ) {
              sent.push(frame.params.expectedSelection)
              const { executionId, text } = frame.params
              messages.push({ executionId, text })
              sentAfter.push(frames)
              socket.send(
                JSON.stringify({
                  type: "res",
                  id: frame.id,
                  ok: false,
                  error: { code: "selection_changed", message: "Selection changed" },
                }),
              )
            } else server.send(raw)
          })
          server.onMessage((raw) => {
            const frame = JSON.parse(String(raw))
            if (teamModel && frame.payload?.channels?.length) {
              frame.payload.channels[0].owner = { kind: "group", id: teamId }
              socket.send(JSON.stringify(frame))
              return
            }
            if (
              frame.event === "conversation.view" &&
              frame.payload.view.conversationId === conversationId
            ) {
              frames++
              frame.payload.view.handoffs = handoffs
              socket.send(JSON.stringify(frame))
            } else socket.send(raw)
          })
        })
        await page.reload({ waitUntil: "domcontentloaded" })
        const dock = await openChat(page, conversationId)
        const pane = page.locator(chat.focusedPane)
        const dividers = pane.locator(chat.handoffLine)
        await dividers.nth(2).waitFor({ timeout: STEP_MS })
        assert.equal(await dividers.count(), 3)
        const sizes = []
        for (const [index, text] of [
          "Forked from another chat",
          `Switched to ${current.displayName}`,
          "Started fresh",
        ].entries()) {
          const divider = dividers.nth(index)
          assert.ok((await divider.innerText()).includes(text))
          sizes.push(await visibleRow(divider))
        }
        const field = dock.getByRole("textbox", { name: "Message" }).first()
        await field.fill("Send on the original model")
        await field.press("Enter")
        const changed = pane.locator("[data-unsent].workspace-unsent")
        const changedSize = await visibleRow(changed)
        assert.ok(
          (await changed.innerText()).includes("The model changed in another window"),
        )
        assert.equal(
          await changed.locator("[data-unsent-retry]").innerText(),
          `Send on ${current.displayName}`,
        )
        assert.deepEqual(sent, [to])
        const beforeRetry = frames
        await changed.locator("[data-unsent-retry]").click()
        await waitFor(
          () => sent.length,
          (count) => count === 2,
          abort,
          "Retry after fresh view",
        )
        assert.ok(sentAfter[1] > beforeRetry)
        assert.deepEqual(sent, [to, to])
        assert.equal(messages[0].text, "Send on the original model")
        assert.ok(messages[0].executionId)
        assert.deepEqual(messages[1], messages[0])
        await changed.locator("[data-unsent-dismiss]").click()
        await codex.queueTurn({
          steps: [
            { do: "text", chunks: ["Working until stopped."] },
            { do: "wait-cancel" },
          ],
        })
        await client.conversation.submit(
          client.conversation.prepare(conversationId, "Keep working"),
        )
        await pane
          .getByText("Working until stopped.")
          .first()
          .waitFor({ timeout: STEP_MS })
        await pickModel(page, dock, target.displayName)
        await field.fill("Use the new model after this turn")
        await field.press("Enter")
        const waiting = pane.locator("[data-waiting-model]")
        const waitingSize = await visibleRow(waiting)
        assert.ok((await waiting.innerText()).includes("Waiting for this turn to finish"))
        await waiting.getByRole("button", { name: "Remove" }).click()
        await waiting.waitFor({ state: "detached", timeout: STEP_MS })
        await dock.getByRole("button", { name: "Stop", exact: true }).click()
        assert.deepEqual(sent, [to, to])
        teamModel = current.modelId
        await page.reload({ waitUntil: "domcontentloaded" })
        const teamDock = await openChat(page, conversationId)
        await teamDock
          .locator('[data-profile-picker][aria-label="Profile: Review"]')
          .waitFor({ timeout: STEP_MS })
        const teamField = teamDock.getByRole("textbox", { name: "Message" }).first()
        await teamField.fill("Review the original words")
        await teamField.press("Enter")
        const teamSize = await visibleRow(changed)
        const retry = changed.locator("[data-unsent-retry]")
        assert.equal(await retry.innerText(), "Retry")
        teamModel = target.modelId
        await teamField.fill("Keep this draft")
        await retry.click()
        await waitFor(
          () => sent.length,
          (count) => count === 4,
          abort,
          "Retry on the refreshed team profile",
        )
        assert.deepEqual(sent.slice(2), [to, { agent: "codex", model: target.modelId }])
        assert.equal(messages[2].text, "Review the original words")
        assert.ok(messages[2].executionId)
        assert.deepEqual(messages[3], messages[2])
        assert.equal(await teamField.inputValue(), "Keep this draft")
        assert.deepEqual(window.errors(), [])
        console.error(
          JSON.stringify({
            engine,
            sizes,
            changedSize,
            waitingSize,
            teamSize,
            beforeRetry,
            sentAfter,
          }),
        )
      } finally {
        await window.close()
      }
    }
  },
)

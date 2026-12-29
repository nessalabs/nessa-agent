import assert from "node:assert/strict"
import {
  advancedMode,
  closeSettings,
  gateway,
  mock,
  story,
  waitFor,
} from "../../src/index.ts"
import {
  ACCESS_VALUES,
  chat,
  openChat,
  pickAccessMode,
  waitForAccessMode,
} from "../pages/chat.ts"
import { replyText, seedConversation, sendFromDock, waitForTurn } from "../turns.ts"

const AGENTS = ["claude", "codex"] as const

export default story(
  {
    rule: "ACCESS-006",
    scenario: "full-on-every-claude-and-codex-model",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: {
      gateway: gateway.local(),
      agents: { claude: mock.claude(), codex: mock.codex() },
    },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const { items } = await client.agents.list()
    const chats = []
    for (const agent of AGENTS) {
      const models = items.find((item) => item.agent === agent)?.models ?? []
      const modesOf = (model: (typeof models)[number]) =>
        model.approvalModes.map((mode) => mode.id)
      assert.ok(models.length > 1, `${agent} lists its models`)
      for (const model of models) {
        assert.ok(modesOf(model).includes("ask"), `${model.modelId} offers Ask`)
        assert.ok(modesOf(model).includes("full"), `${model.modelId} offers Full`)
      }
      const untested = models.find((model) => !modesOf(model).includes("auto"))
      assert.ok(untested, `${agent} lists a model Auto is not offered on`)
      const mocked = world.agent(agent)
      const { conversationId } = await seedConversation(
        client,
        (turn) => mocked.queueTurn(turn),
        agent,
        `seed a ${agent} chat on an untested model`,
        abort,
        "ask",
      )
      await client.sessions.setModel({
        sessionId: conversationId,
        model: untested.modelId,
      })
      await waitFor(
        () => client.sessions.get({ sessionId: conversationId }),
        (view) =>
          view.runtime?.model === untested.modelId && view.modelChange === undefined,
        abort,
        `${agent} chat to run ${untested.modelId}`,
      )
      chats.push({ conversationId, mocked })
    }

    const window = await people.owner.window("chromium")
    try {
      await advancedMode(window.page, abort)
      await closeSettings(window.page, abort)
      for (const { conversationId, mocked } of chats) {
        const dock = await openChat(window.page, conversationId)
        await pickAccessMode(window.page, dock, "full", abort)
        await waitForAccessMode(client, conversationId, "full", abort)
        await waitFor(
          () => dock.locator(chat.accessShield).getAttribute("data-access-mode"),
          (mode) => mode === ACCESS_VALUES.full,
          abort,
          "access shield to reflect full mode",
        )

        await mocked.queueTurn({
          steps: [
            {
              do: "permission",
              title: "Report the rows",
              kind: "execute",
              rawInput: { command: "echo rows" },
              allow: [{ do: "text", chunks: ["Ran without asking."] }, { do: "end" }],
              deny: [{ do: "text", chunks: ["Denied."] }, { do: "end" }],
            },
          ],
        })
        const prompt = "run a command with full access"
        const seen = await sendFromDock(client, conversationId, dock, prompt)
        const { view, turn } = await waitForTurn(
          client,
          conversationId,
          seen,
          prompt,
          abort,
          "full access turn to complete without a review",
        )
        assert.equal(turn.status, "completed")
        assert.equal(view.permissions.length, 0)
        assert.ok(replyText(turn).includes("Ran without asking."))
      }
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)

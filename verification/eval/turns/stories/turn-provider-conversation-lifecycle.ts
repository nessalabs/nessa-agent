import assert from "node:assert/strict"
import { rmSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { answerReviewCard, openChat } from "../pages/chat.ts"
import { listedModels, otherModel } from "../pages/listed-models.ts"
import {
  STEP_MS,
  agentControlDir,
  replyText,
  sendFromDock,
  waitForTurn,
} from "../turns.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

const PROVIDERS = ["codex", "claude", "opencode", "kiro"] as const

function reviewedTool(provider: (typeof PROVIDERS)[number]) {
  return provider === "claude"
    ? {
        kind: "edit",
        rawInput: { file_path: "notes.txt", old_string: "draft", new_string: "final" },
      }
    : { kind: "execute", rawInput: { command: "node --version" } }
}

export default story(
  {
    rule: "TURN-001",
    scenario: "provider-conversation-lifecycle",
    needs: [
      "world.local",
      "agent.mock",
      "agent.mock.claude",
      "agent.mock.opencode",
      "agent.mock.kiro",
      "world.window.chromium",
    ],
    world: {
      gateway: gateway.local(),
      agents: {
        codex: mock.codex(),
        claude: mock.claude(),
        opencode: mock.opencode(),
        kiro: mock.kiro(),
      },
    },
  },
  async ({ world, people, abort }) => {
    let client = await people.owner.app()
    const sessions = new Map<
      (typeof PROVIDERS)[number],
      {
        readonly conversationId: string
        readonly sessionId: string
        readonly turns: Set<string>
      }
    >()

    const window = await people.owner.window("chromium")
    try {
      for (const provider of PROVIDERS) {
        const agent = world.agent(provider)
        const { conversationId } = await newChat(client, {
          agent: provider,
          approvalMode: "ask",
        })

        await agent.queueTurn({
          steps: [
            { do: "text", chunks: ["provider-session:new ", "${session.id}"] },
            { do: "end" },
          ],
        })
        const startPrompt = `start ${provider} provider conversation`
        await sendText(client, conversationId, startPrompt)
        const { view: initial, turn: firstTurn } = await waitForTurn(
          client,
          conversationId,
          new Set(),
          startPrompt,
          abort,
          `${provider} initial turn to complete`,
        )
        assert.equal(firstTurn.status, "completed")
        assert.equal(initial.runtime?.agent, provider)
        assert.equal(initial.approvalMode, "ask")
        const firstReply = replyText(firstTurn)
        assert.ok(firstReply.startsWith("provider-session:new "))
        const sessionId = firstReply.slice("provider-session:new ".length)
        assert.ok(sessionId.length > 0)

        const dock = await openChat(window.page, conversationId)
        await window.page.getByText(firstReply).first().waitFor({ timeout: STEP_MS })

        const reviewTitle = `${provider} provider review`
        await agent.queueTurn({
          steps: [
            {
              do: "permission",
              title: reviewTitle,
              ...reviewedTool(provider),
              allow: [
                { do: "text", chunks: ["provider-tool:", "${session.id}"] },
                { do: "end" },
              ],
              deny: [{ do: "text", chunks: ["denied"] }, { do: "end" }],
            },
          ],
        })
        const toolPrompt = `run reviewed tool on ${provider}`
        const seenBeforeTool = await sendFromDock(
          client,
          conversationId,
          dock,
          toolPrompt,
        )
        await answerReviewCard(
          client,
          window.page,
          conversationId,
          "allow",
          abort,
          reviewTitle,
        )
        const { view: afterTool, turn: toolTurn } = await waitForTurn(
          client,
          conversationId,
          seenBeforeTool,
          toolPrompt,
          abort,
          `${provider} reviewed tool turn to complete`,
        )
        assert.equal(toolTurn.status, "completed")
        assert.equal(afterTool.permissions.length, 0)
        assert.equal(replyText(toolTurn), `provider-tool:${sessionId}`)
        await window.page
          .getByText(`provider-tool:${sessionId}`)
          .first()
          .waitFor({ timeout: STEP_MS })

        sessions.set(provider, {
          conversationId,
          sessionId,
          turns: new Set(afterTool.messages.map((each) => each.executionId)),
        })
      }
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }

    await world.server.restart()
    client = await people.owner.app()

    for (const provider of PROVIDERS) {
      const state = sessions.get(provider)
      assert.ok(state)
      const agent = world.agent(provider)
      await agent.queueTurn({
        steps: [
          { do: "text", chunks: ["provider-session:resume ", "${session.id}"] },
          { do: "end" },
        ],
      })
      const reopenPrompt = `reopen ${provider} conversation after restart`
      await sendText(client, state.conversationId, reopenPrompt)
      const { view: afterReopen, turn: resumedTurn } = await waitForTurn(
        client,
        state.conversationId,
        state.turns,
        reopenPrompt,
        abort,
        `${provider} reopened turn after restart to complete`,
      )
      assert.equal(resumedTurn.status, "completed")
      assert.equal(afterReopen.runtime?.agent, provider)
      assert.equal(replyText(resumedTurn), `provider-session:resume ${state.sessionId}`)
      for (const oldId of state.turns) {
        assert.ok(afterReopen.messages.some((each) => each.executionId === oldId))
      }
    }

    const kiroState = sessions.get("kiro")
    assert.ok(kiroState)
    const kiroView = await client.calls.sessions.get({
      conversationId: kiroState.conversationId,
    })
    const listed = await listedModels(client)
    const kiroCurrent = listed.find(
      (row) => row.agent === "kiro" && row.modelId === kiroView.runtime?.model,
    )
    const kiroOther = otherModel(listed, kiroCurrent)
    assert.ok(kiroCurrent && kiroOther, "the gateway must list a second kiro model")

    assert.ok(world.gateway)
    const modeElsewhere = join(
      agentControlDir(world.gateway.namespace, "kiro"),
      "mode-elsewhere",
    )
    const handoffsBefore = kiroView.handoffs.length
    writeFileSync(modeElsewhere, "")
    try {
      await client.calls.sessions
        .setModel({ conversationId: kiroState.conversationId, model: kiroOther.modelId })
        .then(
          () => undefined,
          (error: { readonly code?: string }) => {
            assert.equal(error.code, "model_change_uncertain")
          },
        )
    } finally {
      rmSync(modeElsewhere, { force: true })
    }

    const kiroAfter = await waitFor(
      () => client.calls.sessions.get({ conversationId: kiroState.conversationId }),
      (view) =>
        view.modelChange === undefined && view.runtime?.model === kiroOther.modelId,
      abort,
      "idle kiro chat to hand off to the asked model after mode-elsewhere (MODEL-010)",
    )
    assert.equal(kiroAfter.runtime?.agent, "kiro")
    assert.deepEqual(
      kiroAfter.handoffs
        .slice(handoffsBefore)
        .map((each) => [each.kind, each.from, each.to]),
      [
        [
          "switch",
          { agent: "kiro", model: kiroCurrent.modelId },
          { agent: "kiro", model: kiroOther.modelId },
        ],
      ],
    )
  },
)

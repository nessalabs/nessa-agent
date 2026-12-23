import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { seedConversation, waitForTurn } from "../turns.ts"

const ASK = {
  question: "Keep the old token format?",
  choices: [
    { label: "Keep it", consequence: "Existing scripts keep working." },
    { label: "Switch", consequence: "Older scripts must be updated." },
  ],
  recommended: 0,
  reason: "Active scripts still use it.",
}
const WHY = "The scripts are going away this month."
const RULE = "Never keep an old format for more than a month."

export default story(
  {
    rule: "SESSAREA-030",
    scenario: "decisions-from-waiting-to-the-log",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const chats = client.conversation
    const codex = world.agent("codex")
    const { conversationId } = await seedConversation(
      client,
      (turn) => codex.queueTurn(turn),
      "codex",
      "a chat that asks",
      abort,
    )

    const { rev } = await chats.decisionHelperSettings()
    const set = await chats.setDecisionHelper({
      change: { kind: "set", key: "screen", value: false },
      baseRev: rev,
    })
    assert.equal((await chats.decisionHelperSettings()).rev, set.helper.rev)
    assert.deepEqual((await chats.decisionHelperQueue()).returned, [])
    await assert.rejects(
      chats.setDecisionHelper({
        change: { kind: "set", key: "screen", value: true },
        baseRev: rev,
      }),
    )

    const settled = async (text: string, turn: unknown) => {
      const seen = new Set(
        (await chats.read(conversationId)).messages.map((each) => each.executionId),
      )
      await codex.queueTurn(turn)
      await chats.submit(chats.prepare(conversationId, text))
      await waitForTurn(client, conversationId, seen, text, abort, text)
    }
    await settled("ask about the tokens", {
      steps: [
        {
          do: "tool",
          title: "Ask the owner",
          call: { server: "nessa-agents", tool: "ask_owner", arguments: ASK },
          save: "asked",
        },
        { do: "text", chunks: ["Waiting for you."] },
        { do: "end" },
      ],
    })
    const told = await waitFor(
      () => chats.decisions(conversationId),
      ({ decisions }) => decisions.length === 1,
      abort,
      "the decision to wait",
    )
    const askId = told.decisions[0]?.ask.askId
    assert.ok(askId)
    assert.equal(told.decisions[0]?.ask.question, ASK.question)

    const paused = async () =>
      (await chats.decisions(conversationId)).decisions[0]?.autoPickPaused === true
    assert.equal(await chats.pauseAutoPick(conversationId, askId, true), true)
    assert.equal(await paused(), true)
    assert.equal(await chats.pauseAutoPick(conversationId, askId, false), true)
    assert.equal(await paused(), false)

    await settled("Switch", {
      steps: [{ do: "text", chunks: ["Switching."] }, { do: "end" }],
    })
    assert.equal(await chats.pauseAutoPick(conversationId, askId, true), false)
    const { rows } = await waitFor(
      () => chats.decisionLog(),
      (log) => log.rows[0]?.outcome?.state === "decided",
      abort,
      "the decision to reach the log",
    )
    assert.equal(rows.length, 1)
    assert.equal(rows[0]?.askId, askId)
    assert.equal(rows[0]?.againstRecommendation, true)

    assert.equal((await chats.explainDecision(askId, WHY, conversationId)).reason, WHY)
    assert.equal((await chats.decisionLog()).rows[0]?.reason, WHY)
    const { totals } = await chats.decisionOverview()
    assert.equal(totals.decided, 1)
    assert.equal(totals.against, 1)

    const projectId = rows[0]?.projectId
    assert.ok(projectId)
    const { proposal } = await chats.changeRule({
      projectId,
      action: "propose",
      text: RULE,
    })
    assert.ok(proposal)
    const waiting = await chats.projectRules(projectId)
    assert.deepEqual(
      waiting.proposals.map((each) => each.text),
      [RULE],
    )
    await chats.changeRule({
      projectId,
      action: "confirm",
      proposalId: proposal.id,
    })
    const kept = await chats.projectRules(projectId)
    assert.deepEqual(kept.proposals, [])
    assert.deepEqual(
      kept.rules.map((each) => each.text),
      [RULE],
    )
    await assert.rejects(
      chats.explainDecision("f".repeat(32), WHY),
      "a reason for a decision nobody asked is refused",
    )
  },
)

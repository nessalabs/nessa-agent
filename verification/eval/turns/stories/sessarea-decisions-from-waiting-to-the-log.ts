import assert from "node:assert/strict"
import { sendText } from "../../src/client-steps.ts"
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
    const chats = client.sessions
    const codex = world.agent("codex")
    const { conversationId } = await seedConversation(
      client,
      (turn) => codex.queueTurn(turn),
      "codex",
      "a chat that asks",
      abort,
    )

    const { revision: rev } = await chats.getDecisionHelper()
    const set = await chats.setDecisionHelper({
      change: { kind: "set", key: "screen", value: false },
      ifRevision: rev,
    })
    assert.equal((await chats.getDecisionHelper()).revision, set.helper.revision)
    assert.deepEqual((await chats.getDecisionHelperQueue()).returned, [])
    await assert.rejects(
      chats.setDecisionHelper({
        change: { kind: "set", key: "screen", value: true },
        ifRevision: rev,
      }),
    )

    const settled = async (text: string, turn: unknown) => {
      const seen = new Set(
        (await chats.get({ sessionId: conversationId })).messages.map(
          (each) => each.turnId,
        ),
      )
      await codex.queueTurn(turn)
      await sendText(client, conversationId, text)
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
      () => chats.listDecisions({ sessionId: conversationId }),
      ({ items: decisions }) => decisions.length === 1,
      abort,
      "the decision to wait",
    )
    const askId = told.items[0]?.ask.askId
    assert.ok(askId)
    assert.equal(told.items[0]?.ask.question, ASK.question)

    const paused = async () =>
      (await chats.listDecisions({ sessionId: conversationId })).items[0]
        ?.autoPickPaused === true
    assert.equal(
      (
        await chats.setDecisionAutoPick({
          sessionId: conversationId,
          askId,
          paused: true,
        })
      ).applied,
      true,
    )
    assert.equal(await paused(), true)
    assert.equal(
      (
        await chats.setDecisionAutoPick({
          sessionId: conversationId,
          askId,
          paused: false,
        })
      ).applied,
      true,
    )
    assert.equal(await paused(), false)

    await settled("Switch", {
      steps: [{ do: "text", chunks: ["Switching."] }, { do: "end" }],
    })
    assert.equal(
      (
        await chats.setDecisionAutoPick({
          sessionId: conversationId,
          askId,
          paused: true,
        })
      ).applied,
      false,
    )
    const { items: rows } = await waitFor(
      () => chats.listSettledDecisions(),
      (log) => log.items[0]?.outcome?.state === "decided",
      abort,
      "the decision to reach the log",
    )
    assert.equal(rows.length, 1)
    assert.equal(rows[0]?.askId, askId)
    assert.equal(rows[0]?.againstRecommendation, true)

    assert.equal(
      (await chats.explainDecision({ askId, reason: WHY, sessionId: conversationId }))
        .reason,
      WHY,
    )
    assert.equal((await chats.listSettledDecisions()).items[0]?.reason, WHY)
    const { totals } = await chats.getDecisionOverview()
    assert.equal(totals.decided, 1)
    assert.equal(totals.against, 1)

    const projectId = rows[0]?.projectId
    assert.ok(projectId)
    const { proposal } = await client.projects.changeRule({
      projectId,
      action: "propose",
      text: RULE,
    })
    assert.ok(proposal)
    const waiting = await client.projects.listRules({ projectId })
    assert.deepEqual(
      waiting.proposals.map((each) => each.text),
      [RULE],
    )
    await client.projects.changeRule({
      projectId,
      action: "confirm",
      proposalId: proposal.proposalId,
    })
    const kept = await client.projects.listRules({ projectId })
    assert.deepEqual(kept.proposals, [])
    assert.deepEqual(
      kept.items.map((each) => each.text),
      [RULE],
    )
    await assert.rejects(
      chats.explainDecision({ askId: "f".repeat(32), reason: WHY }),
      "a reason for a decision nobody asked is refused",
    )
  },
)

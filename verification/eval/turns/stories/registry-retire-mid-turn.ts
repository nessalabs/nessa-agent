import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { QUOKKA, publishCatalogAgents, standInProgram } from "../catalog-agents.ts"
import { answerReviewCard, chat, openChat } from "../pages/chat.ts"
import { replyText, seedConversation, sendFromDock, waitForTurn } from "../turns.ts"

const ACROSS = "a turn across the retirement"
const AFTER = "a turn after the retirement"
const BACK = "a turn after quokka is listed again"
const QUESTION = "finish_after_retirement"

export default story(
  {
    rule: "AGENT-031",
    scenario: "registry-retire-mid-turn",
    needs: ["world.local", "catalog.agents", "agent.mock", "world.window.chromium"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, abort }) => {
    const quokka = await standInProgram(world.controlDir, QUOKKA)
    const entry = { name: QUOKKA, program: QUOKKA, arguments: ["acp"] }
    publishCatalogAgents(world.controlDir, [entry])
    const client = await people.owner.app()
    const described = async () =>
      (await client.agents.listDetails()).items.find((agent) => agent.name === QUOKKA)
    const listed = async () =>
      (await client.agents.list()).items.some((agent) => agent.agent === QUOKKA)

    const offered = await waitFor(
      described,
      (agent) => agent !== undefined,
      abort,
      "quokka to be offered",
    )
    await client.agents.setEnabled(
      {
        agent: QUOKKA,
        enabled: true,
        ifLaunchDigest: offered?.launch?.launchDigest ?? "",
      },
      { requestId: "enable-quokka" },
    )
    await waitFor(listed, (value) => value, abort, "the enabled quokka to be listed")
    const { conversationId } = await seedConversation(
      client,
      (turn) => quokka.queueTurn(turn),
      QUOKKA,
      "a turn before the retirement",
      abort,
    )
    const window = await people.owner.window("chromium")
    try {
      const dock = await openChat(window.page, conversationId)

      await quokka.queueTurn({
        steps: [
          { do: "text", chunks: ["Started."] },
          {
            do: "permission",
            title: QUESTION,
            kind: "execute",
            rawInput: { command: "echo finish" },
            allow: [{ do: "text", chunks: [" Finished."] }, { do: "end" }],
            deny: [{ do: "text", chunks: [" Denied."] }, { do: "end" }],
          },
        ],
      })
      await sendFromDock(client, conversationId, dock, ACROSS)
      const review = await waitFor(
        async () =>
          (await client.sessions.get({ sessionId: conversationId })).permissions[0],
        (entry) => entry !== undefined,
        abort,
        "the running turn to ask before it finishes",
      )
      assert.ok(review)

      publishCatalogAgents(world.controlDir, [])
      await waitFor(
        described,
        (agent) => agent === undefined,
        abort,
        "quokka to leave the catalog while its turn runs",
      )
      const midTurn = await client.sessions.get({ sessionId: conversationId })
      const running = midTurn.messages.find((message) => message.userText === ACROSS)
      assert.ok(running !== undefined, "the running turn left the chat")
      assert.equal(
        replyText(running),
        "Started.",
        "the turn ended before quokka was retired",
      )
      assert.equal(
        midTurn.permissions[0]?.reviewId,
        review.reviewId,
        "the running turn's question was dropped when quokka was retired",
      )
      await answerReviewCard(
        client,
        window.page,
        conversationId,
        "allow",
        abort,
        QUESTION,
      )
      const across = await waitForTurn(
        client,
        conversationId,
        new Set(),
        ACROSS,
        abort,
        "the running turn to end",
      )
      assert.equal(
        across.turn.status,
        "completed",
        `a running turn lost its agent when the catalog retired it: ${JSON.stringify(across.turn)}`,
      )
      assert.equal(replyText(across.turn), "Started. Finished.")
      assert.equal(await listed(), false, "a retired catalog agent stays listed")
      const kept = await client.sessions.get({ sessionId: conversationId })
      assert.ok(
        kept.messages.some((message) => message.userText === ACROSS),
        "a chat on a retired catalog agent can still be read",
      )

      await waitFor(
        async () =>
          (await client.sessions.get({ sessionId: conversationId })).lifecycle.phase,
        (phase) => phase === "absent",
        abort,
        "the retired agent's idle harness to be ended",
      )
      const unopened = await client.sessions.get({ sessionId: conversationId })
      assert.equal(
        unopened.lifecycle.phase,
        "absent",
        "reading the chat opened its agent",
      )
      assert.ok(
        unopened.messages.some((message) => message.userText === ACROSS),
        "a chat on a retired catalog agent can still be read once its harness ended",
      )
      assert.equal(
        unopened.runtime,
        undefined,
        "a retired agent's chat is read as passive",
      )
      const unsent = window.page
        .locator(chat.focusedPane)
        .locator(".workspace-unsent[data-unsent]")
      await sendFromDock(client, conversationId, dock, AFTER)
      await waitFor(
        async () => await unsent.count(),
        (count) => count === 1,
        abort,
        "the message to a retired catalog agent to be shown as not sent",
      )
      assert.ok(
        (await client.sessions.get({ sessionId: conversationId })).messages.every(
          (message) => message.userText !== AFTER,
        ),
        "a message refused because its agent was retired was kept as a turn",
      )

      publishCatalogAgents(world.controlDir, [entry])
      await waitFor(listed, (value) => value, abort, "quokka to be listed again")
      await quokka.queueTurn({
        steps: [{ do: "text", chunks: ["Back again."] }, { do: "end" }],
      })
      await sendFromDock(client, conversationId, dock, BACK)
      const back = await waitForTurn(
        client,
        conversationId,
        new Set(),
        BACK,
        abort,
        "the chat to run once quokka is listed again",
      )
      assert.equal(back.turn.status, "completed", JSON.stringify(back.turn))
      assert.equal(replyText(back.turn), "Back again.")
    } finally {
      await window.close()
    }
  },
)

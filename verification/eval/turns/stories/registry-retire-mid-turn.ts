import assert from "node:assert/strict"
import { gateway, mock, nessaClient, story, waitFor } from "../../src/index.ts"
import { QUOKKA, publishCatalogAgents, standInProgram } from "../catalog-agents.ts"
import { replyText, seedConversation, waitForTurn } from "../turns.ts"

const ACROSS = "a turn across the retirement"
const AFTER = "a turn after the retirement"
const BACK = "a turn after quokka is listed again"

export default story(
  {
    rule: "AGENT-031",
    scenario: "registry-retire-mid-turn",
    needs: ["world.local", "agent.mock"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, abort }) => {
    const sdk = await nessaClient()
    const quokka = await standInProgram(world.controlDir, QUOKKA)
    const entry = { name: QUOKKA, program: QUOKKA, arguments: ["acp"] }
    publishCatalogAgents(world.controlDir, [entry])
    const client = await people.owner.app()
    const described = async () =>
      (await client.agents.describe()).agents.find((agent) => agent.name === QUOKKA)
    const listed = async () =>
      (await client.agents.list()).agents.some((agent) => agent.agent === QUOKKA)

    const offered = await waitFor(
      described,
      (agent) => agent !== undefined,
      abort,
      "quokka to be offered",
    )
    await client.agents.setEnabled(
      QUOKKA,
      { enabled: true, launchDigest: offered?.launch?.launchDigest ?? "" },
      "enable-quokka",
    )
    await waitFor(listed, (value) => value, abort, "the enabled quokka to be listed")
    const { conversationId } = await seedConversation(
      client,
      (turn) => quokka.queueTurn(turn),
      QUOKKA,
      "a turn before the retirement",
      abort,
    )

    await quokka.queueTurn({
      steps: [
        { do: "text", chunks: ["Started."] },
        {
          do: "permission",
          title: "finish_after_retirement",
          kind: "execute",
          rawInput: { command: "echo finish" },
          allow: [{ do: "text", chunks: [" Finished."] }, { do: "end" }],
          deny: [{ do: "text", chunks: [" Denied."] }, { do: "end" }],
        },
      ],
    })
    await client.conversation.submit(client.conversation.prepare(conversationId, ACROSS))
    const review = await waitFor(
      async () => (await client.conversation.read(conversationId)).permissions[0],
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
    const midTurn = await client.conversation.read(conversationId)
    const running = midTurn.messages.find((message) => message.userText === ACROSS)
    assert.ok(running !== undefined, "the running turn left the chat")
    assert.equal(
      replyText(running),
      "Started.",
      "the turn ended before quokka was retired",
    )
    assert.equal(
      midTurn.permissions[0]?.review,
      review.review,
      "the running turn's question was dropped when quokka was retired",
    )
    const detail = await client.conversation.permissionReview(
      conversationId,
      review.review,
    )
    const allow = detail.options.find((each) => each.effect === "allow")
    assert.ok(allow, "the question offers an allow option")
    const [target] = sdk.permissionTargets({ conversationId, permissions: [detail] })
    assert.ok(target)
    await client.conversation.answer(target, allow.id)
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
    const kept = await client.conversation.read(conversationId)
    assert.ok(
      kept.messages.some((message) => message.userText === ACROSS),
      "a chat on a retired catalog agent can still be read",
    )

    await waitFor(
      async () => (await client.conversation.read(conversationId)).lifecycle.phase,
      (phase) => phase === "absent",
      abort,
      "the retired agent's idle harness to be ended",
    )
    const unopened = await client.conversation.read(conversationId)
    assert.equal(unopened.lifecycle.phase, "absent", "reading the chat opened its agent")
    assert.ok(
      unopened.messages.some((message) => message.userText === ACROSS),
      "a chat on a retired catalog agent can still be read once its harness ended",
    )
    assert.equal(unopened.runtime, undefined, "a retired agent's chat is read as passive")
    await assert.rejects(
      client.conversation.submit(client.conversation.prepare(conversationId, AFTER)),
      (error: unknown) =>
        typeof error === "object" &&
        error !== null &&
        Object.hasOwn(error, "code") &&
        (error as { readonly code: unknown }).code === "agent_unavailable",
      "a message to a retired catalog agent",
    )
    assert.ok(
      (await client.conversation.read(conversationId)).messages.every(
        (message) => message.userText !== AFTER,
      ),
      "a message refused because its agent was retired was kept as a turn",
    )

    publishCatalogAgents(world.controlDir, [entry])
    await waitFor(listed, (value) => value, abort, "quokka to be listed again")
    await quokka.queueTurn({
      steps: [{ do: "text", chunks: ["Back again."] }, { do: "end" }],
    })
    await client.conversation.submit(client.conversation.prepare(conversationId, BACK))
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
  },
)

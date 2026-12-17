import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { QUOKKA, publishCatalogAgents, standInProgram } from "../catalog-agents.ts"
import { replyText, seedConversation, waitForTurn } from "../turns.ts"

const ACROSS = "a turn across the retirement"
const AFTER = "a turn after the retirement"
const BACK = "a turn after quokka is listed again"
const PAUSE_MS = 8_000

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
        { do: "pause", ms: PAUSE_MS },
        { do: "text", chunks: [" Finished."] },
        { do: "end" },
      ],
    })
    await client.conversation.submit(client.conversation.prepare(conversationId, ACROSS))
    await waitFor(
      async () =>
        (await client.conversation.read(conversationId)).messages.find(
          (message) => message.userText === ACROSS,
        ),
      (turn) => turn !== undefined && replyText(turn).startsWith("Started."),
      abort,
      "the turn to be running",
    )

    publishCatalogAgents(world.controlDir, [])
    await waitFor(
      described,
      (agent) => agent === undefined,
      abort,
      "quokka to leave the catalog while its turn runs",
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

    await client.conversation.submit(client.conversation.prepare(conversationId, AFTER))
    const after = await waitForTurn(
      client,
      conversationId,
      new Set(),
      AFTER,
      abort,
      "the turn sent after the retirement to end",
    )
    assert.equal(after.turn.status, "failed", "a retired catalog agent ran a new turn")
    assert.equal(replyText(after.turn), "", "a retired catalog agent answered a new turn")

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

import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { QUOKKA, publishCatalogAgents, standInProgram } from "../catalog-agents.ts"
import { seedConversation, waitForTurn } from "../turns.ts"

const NEXT = "quokka-next"

export default story(
  {
    rule: "AGENT-037",
    scenario: "digest-change-disables",
    needs: ["world.local", "agent.mock"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, abort }) => {
    const quokka = standInProgram(world.controlDir, QUOKKA)
    standInProgram(world.controlDir, NEXT)
    publishCatalogAgents(world.controlDir, [
      { name: QUOKKA, program: QUOKKA, arguments: ["acp"] },
    ])
    const client = await people.owner.app()
    const listed = async () =>
      (await client.agents.list()).agents.some((agent) => agent.agent === QUOKKA)
    const enabled = async () =>
      (await client.agents.describe()).agents.find((agent) => agent.name === QUOKKA)
        ?.enabled

    await waitFor(enabled, (value) => value === false, abort, "quokka to be offered")
    await client.agents.setEnabled(QUOKKA, true, "enable-first")
    await waitFor(listed, (value) => value, abort, "the enabled quokka to be listed")
    const { conversationId } = await seedConversation(
      client,
      (turn) => quokka.queueTurn(turn),
      QUOKKA,
      "a turn before the launch changes",
      abort,
    )

    publishCatalogAgents(world.controlDir, [
      { name: QUOKKA, program: NEXT, arguments: ["acp"] },
    ])
    await waitFor(
      enabled,
      (value) => value === false,
      abort,
      "a changed launch to be disabled",
    )
    assert.equal(await listed(), false, "a changed launch stays listed for chats")

    await quokka.queueTurn({
      steps: [{ do: "text", chunks: ["Ran anyway."] }, { do: "end" }],
    })
    await client.conversation.submit(
      client.conversation.prepare(conversationId, "a turn after the launch changed"),
    )

    await client.agents.setEnabled(QUOKKA, true, "enable-next")
    await waitFor(listed, (value) => value, abort, "the re-enabled quokka to be listed")
    const refused = await waitForTurn(
      client,
      conversationId,
      new Set(),
      "a turn after the launch changed",
      abort,
      "the turn sent while the launch was not enabled to end",
    )
    assert.equal(refused.turn.status, "failed", "a turn ran on a launch nobody enabled")
    const next = standInProgram(world.controlDir, NEXT)
    const { firstTurn } = await seedConversation(
      client,
      (turn) => next.queueTurn(turn),
      QUOKKA,
      "a turn on the enabled new launch",
      abort,
    )
    assert.equal(firstTurn.status, "completed", JSON.stringify(firstTurn))

    publishCatalogAgents(world.controlDir, [])
    await waitFor(
      async () =>
        (await client.agents.describe()).agents.some((agent) => agent.name === QUOKKA),
      (value) => !value,
      abort,
      "a retired catalog agent to leave the description",
    )
    assert.equal(await listed(), false, "a retired catalog agent stays listed")
    await assert.rejects(
      client.conversation.create({ agent: QUOKKA }),
      "a chat opened on a retired catalog agent",
    )
  },
)

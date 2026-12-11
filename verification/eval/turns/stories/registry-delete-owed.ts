import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { QUOKKA, publishCatalogAgents, standInProgram } from "../catalog-agents.ts"
import { seedConversation } from "../turns.ts"

function coded(code: string) {
  return (error: unknown) =>
    typeof error === "object" &&
    error !== null &&
    Object.hasOwn(error, "code") &&
    (error as { readonly code: unknown }).code === code
}

export default story(
  {
    rule: "AGENT-035",
    scenario: "registry-delete-owed",
    needs: ["world.local", "agent.mock"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, abort }) => {
    const quokka = await standInProgram(world.controlDir, QUOKKA)
    publishCatalogAgents(world.controlDir, [
      { name: QUOKKA, program: QUOKKA, arguments: ["acp"] },
    ])
    const client = await people.owner.app()
    const offered = await waitFor(
      async () =>
        (await client.agents.describe()).agents.find((agent) => agent.name === QUOKKA),
      (agent) => agent?.launch !== undefined,
      abort,
      "the catalog's quokka to be described",
    )
    const launchDigest = offered?.launch?.launchDigest ?? ""
    const listedForChats = async () =>
      (await client.agents.list()).agents.some((agent) => agent.agent === QUOKKA)
    await client.agents.setEnabled(QUOKKA, { enabled: true, launchDigest }, "enable-1")
    await waitFor(listedForChats, (listed) => listed, abort, "quokka to be listed")

    const { conversationId, firstTurn } = await seedConversation(
      client,
      (turn) => quokka.queueTurn(turn),
      QUOKKA,
      "a chat on a catalog agent that is deleted later",
      abort,
    )
    assert.equal(firstTurn.status, "completed", JSON.stringify(firstTurn))

    await client.agents.setEnabled(QUOKKA, { enabled: false }, "disable-1")
    await waitFor(
      listedForChats,
      (listed) => !listed,
      abort,
      "quokka to leave the listing",
    )
    await assert.rejects(
      client.conversation.delete(conversationId),
      coded("conversation_erasure_incomplete"),
      "a chat of an agent this gateway does not offer is deleted with its erasure owed",
    )

    await client.agents.setEnabled(QUOKKA, { enabled: true, launchDigest }, "enable-2")
    await waitFor(listedForChats, (listed) => listed, abort, "quokka to be listed again")
    await client.conversation.delete(conversationId)
  },
)

import assert from "node:assert/strict"
import { existsSync, readFileSync } from "node:fs"
import { join } from "node:path"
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
    needs: ["world.local", "catalog.agents", "agent.mock"],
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
    const { ControlFile } = await import("@nessalabs/mock-agents")
    const launches = () => {
      const file = join(quokka.control, ControlFile.Launches)
      return existsSync(file)
        ? readFileSync(file, "utf8")
            .split("\n")
            .filter((line) => line.trim() !== "").length
        : 0
    }
    const client = await people.owner.app()
    const offered = await waitFor(
      async () =>
        (await client.agents.listDetails()).items.find((agent) => agent.name === QUOKKA),
      (agent) => agent?.launch !== undefined,
      abort,
      "the catalog's quokka to be described",
    )
    const launchDigest = offered?.launch?.launchDigest ?? ""
    const listedForChats = async () =>
      (await client.agents.list()).items.some((agent) => agent.agent === QUOKKA)
    await client.agents.setEnabled(
      { agent: QUOKKA, enabled: true, ifLaunchDigest: launchDigest },
      { requestId: "enable-1" },
    )
    await waitFor(listedForChats, (listed) => listed, abort, "quokka to be listed")

    const { conversationId, firstTurn } = await seedConversation(
      client,
      (turn) => quokka.queueTurn(turn),
      QUOKKA,
      "a chat on a catalog agent that is deleted later",
      abort,
    )
    assert.equal(firstTurn.status, "completed", JSON.stringify(firstTurn))

    await client.agents.setEnabled(
      { agent: QUOKKA, enabled: false },
      { requestId: "disable-1" },
    )
    const beforeDelete = launches()
    await waitFor(
      listedForChats,
      (listed) => !listed,
      abort,
      "quokka to leave the listing",
    )
    await assert.rejects(
      client.sessions.delete({ sessionId: conversationId }),
      coded("session_erase_incomplete"),
      "a chat of an agent this gateway does not offer is deleted with its erasure owed",
    )

    assert.equal(launches(), beforeDelete, "nothing is started for an agent not offered")
    await client.agents.setEnabled(
      { agent: QUOKKA, enabled: true, ifLaunchDigest: launchDigest },
      { requestId: "enable-2" },
    )
    await waitFor(listedForChats, (listed) => listed, abort, "quokka to be listed again")
    const beforeErasing = launches()
    await client.sessions.delete({ sessionId: conversationId })
    assert.ok(
      launches() > beforeErasing,
      "the owed erasure finished by asking the catalog agent itself",
    )
  },
)

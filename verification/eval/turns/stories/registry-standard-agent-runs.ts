import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import {
  QUOKKA,
  QUOKKA_MODEL,
  publishCatalogAgents,
  standInProgram,
} from "../catalog-agents.ts"
import { replyText, seedConversation } from "../turns.ts"
import { newChat } from "../../src/client-steps.ts"

function coded(code: string) {
  return (error: unknown) =>
    typeof error === "object" &&
    error !== null &&
    Object.hasOwn(error, "code") &&
    (error as { readonly code: unknown }).code === code
}

export default story(
  {
    rule: "AGENT-037",
    scenario: "registry-standard-agent-runs",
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
    const client = await people.owner.app()

    const offered = await waitFor(
      async () =>
        (await client.calls.agents.listDetails()).agents.find(
          (agent) => agent.name === QUOKKA,
        ),
      (agent) => agent !== undefined,
      abort,
      "the catalog's quokka to be described",
    )
    assert.equal(offered?.kind, "standard-acp")
    assert.equal(
      offered?.launch?.program,
      QUOKKA,
      "the launch an admin approves is shown",
    )
    assert.deepEqual(offered?.launch?.arguments, ["acp"])
    const launchDigest = offered?.launch?.launchDigest ?? ""
    assert.equal(offered?.enabled, false, "a catalog agent nobody enabled is not enabled")
    assert.ok(
      (await client.calls.agents.list()).agents.every((agent) => agent.agent !== QUOKKA),
      "a catalog agent nobody enabled is listed for chats",
    )
    await assert.rejects(
      newChat(client, { agent: QUOKKA }),
      "a chat opened on a catalog agent nobody enabled",
    )

    await assert.rejects(
      client.calls.agents.setEnabled(
        { agent: QUOKKA, enabled: true, launchDigest: "0".repeat(64) },
        { requestId: "enable-unseen" },
      ),
      coded("launch_changed"),
      "an enable for a launch the catalog does not list",
    )
    const enabled = await client.calls.agents.setEnabled(
      { agent: QUOKKA, enabled: true, launchDigest },
      { requestId: "enable-quokka" },
    )
    assert.equal(enabled.enabled, true)
    const again = await client.calls.agents.setEnabled(
      { agent: QUOKKA, enabled: true, launchDigest },
      { requestId: "enable-quokka" },
    )
    assert.equal(again.enabled, true, "a retry is answered as the first attempt was")
    assert.equal(again.snapshotId, enabled.snapshotId, "a retry names the first snapshot")
    await assert.rejects(
      client.calls.agents.setEnabled(
        { agent: QUOKKA, enabled: false },
        { requestId: "enable-quokka" },
      ),
      coded("request_reused"),
      "a request id reused for the opposite choice",
    )
    await assert.rejects(
      client.calls.agents.setExecutablePath(
        { agent: QUOKKA, path: "/bin/sh" },
        { requestId: "pin-quokka" },
      ),
      coded("invalid_request"),
      "a pin for a catalog agent, whose entry names its program",
    )
    await assert.rejects(
      client.calls.agents.setEnabled(
        { agent: "codex", enabled: true, launchDigest },
        { requestId: "enable-codex" },
      ),
      coded("not_a_catalog_agent"),
      "a compiled agent enabled from the catalog",
    )

    const listed = await waitFor(
      async () =>
        (await client.calls.agents.list()).agents.find((agent) => agent.agent === QUOKKA),
      (agent) => agent !== undefined,
      abort,
      "the enabled quokka to be listed for chats",
    )
    assert.equal(listed?.defaultModel, QUOKKA_MODEL)
    assert.deepEqual(
      listed?.models.flatMap((model) => model.approvalModes.map((mode) => mode.id)),
      ["ask"],
      "a catalog agent asks before every tool",
    )
    const described = (await client.calls.agents.listDetails()).agents.find(
      (agent) => agent.name === QUOKKA,
    )
    assert.equal(described?.enabled, true)

    const { firstTurn } = await seedConversation(
      client,
      (turn) => quokka.queueTurn(turn),
      QUOKKA,
      "a turn on a catalog agent",
      abort,
    )
    assert.equal(firstTurn.status, "completed", JSON.stringify(firstTurn))
    assert.equal(replyText(firstTurn), "Seed reply.")
  },
)

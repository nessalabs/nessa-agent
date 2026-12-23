import assert from "node:assert/strict"
import { existsSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { QUOKKA, publishCatalogAgents, standInProgram } from "../catalog-agents.ts"
import { replyText, seedConversation, waitForTurn } from "../turns.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

const NEXT = "quokka-next"

export default story(
  {
    rule: "AGENT-037",
    scenario: "digest-change-disables",
    needs: ["world.local", "catalog.agents", "agent.mock"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, abort }) => {
    const quokka = await standInProgram(world.controlDir, QUOKKA)
    await standInProgram(world.controlDir, NEXT)
    publishCatalogAgents(world.controlDir, [
      { name: QUOKKA, program: QUOKKA, arguments: ["acp"] },
    ])
    const client = await people.owner.app()
    const listed = async () =>
      (await client.calls.agents.list()).agents.some((agent) => agent.agent === QUOKKA)
    const described = async () =>
      (await client.calls.agents.listDetails()).agents.find(
        (agent) => agent.name === QUOKKA,
      )
    const enabled = async () => (await described())?.enabled
    const launchDigest = async () => (await described())?.launch?.launchDigest ?? ""

    await waitFor(enabled, (value) => value === false, abort, "quokka to be offered")
    const first = await launchDigest()
    await client.calls.agents.setEnabled(
      { agent: QUOKKA, enabled: true, launchDigest: first },
      { requestId: "enable-first" },
    )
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
    await sendText(client, conversationId, "a turn after the launch changed")

    await assert.rejects(
      client.calls.agents.setEnabled(
        { agent: QUOKKA, enabled: true, launchDigest: first },
        { requestId: "enable-stale" },
      ),
      (error: unknown) =>
        typeof error === "object" &&
        error !== null &&
        Object.hasOwn(error, "code") &&
        (error as { readonly code: unknown }).code === "launch_changed",
      "an enable for the launch the admin saw before it changed",
    )
    const changed = await launchDigest()
    assert.notEqual(changed, first, "a changed program keeps its digest")
    await client.calls.agents.setEnabled(
      { agent: QUOKKA, enabled: true, launchDigest: changed },
      { requestId: "enable-next" },
    )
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
    assert.notEqual(
      replyText(refused.turn),
      "Ran anyway.",
      "the program the old launch started answered the turn",
    )
    const next = await standInProgram(world.controlDir, NEXT)
    const { firstTurn } = await seedConversation(
      client,
      (turn) => next.queueTurn(turn),
      QUOKKA,
      "a turn on the enabled new launch",
      abort,
    )
    assert.equal(firstTurn.status, "completed", JSON.stringify(firstTurn))

    const nextLaunches = () => {
      const file = join(next.control, "launches.jsonl")
      return existsSync(file)
        ? readFileSync(file, "utf8")
            .split("\n")
            .filter((line) => line !== "").length
        : 0
    }
    await waitFor(
      async () =>
        (await client.calls.sessions.get({ conversationId })).lifecycle.phase ===
          "absent" || nextLaunches() >= 2,
      (ended) => ended,
      abort,
      "the harness of the launch nobody enabled to be ended",
    )
    await next.queueTurn({
      steps: [{ do: "text", chunks: ["On the new launch."] }, { do: "end" }],
    })
    await sendText(client, conversationId, "a turn once the old harness ended")
    const resumed = await waitForTurn(
      client,
      conversationId,
      new Set(),
      "a turn once the old harness ended",
      abort,
      "the chat to run on the newly enabled launch",
    )
    assert.equal(resumed.turn.status, "completed", JSON.stringify(resumed.turn))
    assert.equal(replyText(resumed.turn), "On the new launch.")

    publishCatalogAgents(world.controlDir, [])
    await waitFor(
      async () =>
        (await client.calls.agents.listDetails()).agents.some(
          (agent) => agent.name === QUOKKA,
        ),
      (value) => !value,
      abort,
      "a retired catalog agent to leave the description",
    )
    assert.equal(await listed(), false, "a retired catalog agent stays listed")
    await assert.rejects(
      newChat(client, { agent: QUOKKA }),
      (error: unknown) =>
        typeof error === "object" &&
        error !== null &&
        Object.hasOwn(error, "code") &&
        (error as { readonly code: unknown }).code === "agent_unavailable",
      "a chat opened on a retired catalog agent",
    )
  },
)

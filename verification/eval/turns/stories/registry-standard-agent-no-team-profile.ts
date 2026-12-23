import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { QUOKKA, publishCatalogAgents, standInProgram } from "../catalog-agents.ts"

export default story(
  {
    rule: "AGENT-039",
    scenario: "registry-standard-agent-no-team-profile",
    needs: ["world.local", "catalog.agents", "agent.mock"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, abort }) => {
    await standInProgram(world.controlDir, QUOKKA)
    publishCatalogAgents(world.controlDir, [
      { name: QUOKKA, program: QUOKKA, arguments: ["acp"] },
    ])
    const client = await people.owner.app()

    const agents = await waitFor(
      async () => (await client.calls.agents.listDetails()).agents,
      (described) => described.some((agent) => agent.name === QUOKKA),
      abort,
      "the catalog's quokka to be described",
    )
    const runs = Object.fromEntries(
      agents.map((agent) => [agent.name, agent.runsTeamProfiles]),
    )
    assert.equal(runs[QUOKKA], false, "a catalog agent never runs a team profile")
    assert.equal(runs.claude, true, "Claude runs team profiles")
    assert.equal(runs.codex, true, "Codex runs team profiles")
    assert.equal(runs.opencode, false, "an agent without sandbox egress does not")
  },
)

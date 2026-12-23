import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asOwner } from "../client.ts"
import { waitForBrief } from "../turns.ts"
import { LEAD_AGENT, WITH_PROJECTS, agentWorld } from "../world.ts"

export default story(
  {
    rule: "ILEAD-005",
    scenario: "brief-before-a-kill-runs-once",
    needs: [...WITH_PROJECTS, "fault.kill"],
    world: agentWorld(),
  },
  async ({ world, people, abort }) => {
    const created = await asOwner(people, async (client) =>
      client.calls.issues
        .create({
          projectId: "default",
          title: "Brief survives a gateway kill",
          startLead: { agent: LEAD_AGENT },
        })
        .then(({ issue }) => issue),
    )
    const leadId = created.lead?.threadId
    assert.ok(leadId, "created issue has no lead thread")

    await world.faults.kill("gateway", "SIGKILL")
    await world.faults.restart("gateway")

    await asOwner(people, async (client) => {
      await waitForBrief(client, leadId, created, abort)
    })
  },
)

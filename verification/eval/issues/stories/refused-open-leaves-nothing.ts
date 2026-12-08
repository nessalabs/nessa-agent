import assert from "node:assert/strict"
import { story, waitFor } from "../../src/index.ts"
import { madeSince, sessions } from "../agent-sessions.ts"
import { asOwner, everyIssue, refusal } from "../client.ts"
import { LEAD_AGENT, WITH_PROJECTS, agentWorld } from "../world.ts"

const NO_SUCH_PARENT = "iss_00000000000000000000000000000000"

export default story(
  {
    rule: "ISSUE-004",
    scenario: "refused-open-leaves-no-thread",
    needs: WITH_PROJECTS,
    world: agentWorld(),
  },
  async ({ people, agents, abort }) => {
    const agent = agents[LEAD_AGENT]
    await asOwner(people, async (client) => {
      const parent = await client.issues.create({
        projectId: "default",
        title: "A real parent",
      })
      const beforeLed = await sessions(agent)
      const led = await client.issues.create({
        projectId: "default",
        title: "Under a real parent",
        parent: parent.issueId,
        startLead: { agent: LEAD_AGENT },
      })
      const afterLed = await waitFor(
        () => sessions(agent),
        (now) => madeSince(beforeLed, now).length > 0,
        abort,
        "the lead's session in the agent's frames",
      )
      const started = madeSince(beforeLed, afterLed)
      assert.equal(
        started.length,
        1,
        `opening with a lead started ${JSON.stringify(started)}`,
      )
      assert.ok(!afterLed.deleted.has(started[0]), "the taken open's thread was removed")
      assert.notEqual(led.lead, undefined)
      const title = "Under no parent"
      const opened = await refusal(
        client.issues.create({
          projectId: "default",
          title,
          parent: NO_SUCH_PARENT,
          startLead: { agent: LEAD_AGENT },
        }),
      )
      assert.equal(opened?.code, "issue_not_found")
      await client.issues.create({
        projectId: "default",
        title: "Opened after the refusal",
        startLead: { agent: LEAD_AGENT },
      })
      await waitFor(
        () => agent.frames(),
        (frames) =>
          frames.some(
            (each) =>
              each.direction === "received" &&
              JSON.stringify(each.frame).includes("Opened after the refusal"),
          ),
        abort,
        "the later open's brief in the agent's frames",
      )
      const afterRefused = await sessions(agent)
      const left = madeSince(afterLed, afterRefused).filter(
        (id) => !afterRefused.deleted.has(id),
      )
      assert.equal(
        left.length,
        1,
        `the refused open left the thread it started: ${JSON.stringify(left)} kept beside the later open's`,
      )
      assert.ok(
        !afterRefused.deleted.has(started[0]),
        "the refusal removed another thread",
      )
      const issues = await everyIssue(client)
      assert.deepEqual(
        issues.filter((each) => each.title === title),
        [],
      )
    })
  },
)

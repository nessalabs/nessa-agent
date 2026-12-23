import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { madeSince, sessions, sessionsThrough } from "../agent-sessions.ts"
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
      const parent = (
        await client.calls.issues.create({ projectId: "default", title: "A real parent" })
      ).issue
      const beforeLed = await sessions(agent)
      const led = (
        await client.calls.issues.create({
          projectId: "default",
          title: "Under a real parent",
          parent: parent.issueId,
          startLead: { agent: LEAD_AGENT },
        })
      ).issue
      const led1 = await sessionsThrough(agent, "Under a real parent", abort)
      const afterLed = led1.sessions
      const started = madeSince(beforeLed, afterLed)
      assert.ok(started.includes(led1.briefed), "opening with a lead started its thread")
      assert.ok(
        !afterLed.deleted.has(led1.briefed),
        "the taken open's thread was removed",
      )
      assert.notEqual(led.lead, undefined)
      const title = "Under no parent"
      const opened = await refusal(
        client.calls.issues
          .create({
            projectId: "default",
            title,
            parent: NO_SUCH_PARENT,
            startLead: { agent: LEAD_AGENT },
          })
          .then(({ issue }) => issue),
      )
      assert.equal(opened?.code, "issue_not_found")
      await client.calls.issues.create({
        projectId: "default",
        title: "Opened after the refusal",
        startLead: { agent: LEAD_AGENT },
      })
      const later = await sessionsThrough(agent, "Opened after the refusal", abort)
      const afterRefused = later.sessions
      const left = madeSince(afterLed, afterRefused).filter(
        (id) => !afterRefused.deleted.has(id),
      )
      assert.deepEqual(
        left,
        [later.briefed],
        "the refused open left the thread it started",
      )
      assert.ok(
        !afterRefused.deleted.has(led1.briefed),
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

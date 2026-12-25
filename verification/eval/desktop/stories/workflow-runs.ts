import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story } from "../../src/index.ts"
import { AGENT, appWorld, installedApp } from "../apps.ts"
import { refusal } from "../conversations.ts"
import { REFUNDS, runOnce, says, standings } from "../workflow-parts.ts"

export default story(
  {
    rule: "WORKFLOW-016",
    scenario: "a-plugin-runs-one-to-its-end",
    needs: ["world.local", "agent.mock"],
    world: appWorld(),
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const { app: maker } = await installedApp(world, owner, "maker", [
      "workflows.change.everywhere",
    ])
    const { app: reader } = await installedApp(world, owner, "reader", [
      "workflows.read.everywhere",
    ])
    const { app: other } = await installedApp(world, owner, "other", ["sessions.change"])
    try {
      const workflowId = randomUUID()
      const asked = () => ({ requestId: randomUUID() })
      const [, ...unread] = REFUNDS.links
      const unfinished = await maker.workflows.save(
        { workflowId, ifRevision: 0, form: { ...REFUNDS, links: unread } },
        asked(),
      )
      assert.deepEqual(unfinished.gaps[0], {
        stepId: "start",
        missing: "nothing_after_start",
      })
      const start = (ifRevision: number, text: string) => ({
        runId: randomUUID(),
        workflowId,
        ifRevision,
        inputJson: JSON.stringify({ paid: 84, text }),
      })
      assert.equal(
        await refusal(maker.workflows.startRun(start(1, "angry"), asked())),
        "workflow_unfinished",
        "WORKFLOW-005 a-run-is-refused",
      )
      const saved = await maker.workflows.save(
        { workflowId, ifRevision: 1, form: REFUNDS },
        asked(),
      )
      assert.deepEqual(saved, { revision: 2, gaps: [] })

      assert.equal((await reader.workflows.list({})).items[0]?.name, "Refunds")
      assert.equal(
        (await owner.workflows.get({ workflowId })).revision,
        2,
        "WORKFLOW-017 the-persons-own: what a plugin saves is its person's",
      )
      for (const refused of [
        () => reader.workflows.startRun(start(2, "angry"), asked()),
        () => other.workflows.startRun(start(2, "angry"), asked()),
        () => other.workflows.list({}),
      ])
        assert.equal(await refusal(refused()), "not_allowed", "APPRIGHT-020")

      await world.agent(AGENT).queueTurn(says("So sorry, here is your money."))
      const angry = start(2, "I am angry")
      await maker.workflows.startRun(angry, asked())
      const asking = await runOnce(
        maker,
        angry.runId,
        ({ steps }) => steps.some(({ standing }) => standing === "asking"),
        abort,
        "WORKFLOW-016 agent-then-question: the agent to answer and the question to wait",
      )
      const replied = asking.steps.find(({ stepId }) => stepId === "sorry")
      assert.equal(replied?.gave, JSON.stringify("So sorry, here is your money."))
      assert.equal(standings(asking).paid, "next")
      assert.ok(replied?.sessionId)

      await world.server.restart()
      const again = await people.owner.app()
      const waits = await runOnce(
        again,
        angry.runId,
        ({ steps }) => steps.some(({ standing }) => standing === "asking"),
        abort,
        "WORKFLOW-007 a-question-waits-over-a-restart",
      )
      assert.equal(waits.standing, "running")
      await again.workflows.answerRun(
        { runId: angry.runId, stepId: "pay", yes: true },
        asked(),
      )
      const done = await runOnce(
        again,
        angry.runId,
        ({ standing }) => standing === "done",
        abort,
        "WORKFLOW-008: the run to end once it is answered",
      )
      assert.equal(standings(done).end, "passed_by")
      assert.deepEqual(
        await again.workflows.getRunStep({ runId: angry.runId, stepId: "paid" }),
        { json: "84" },
      )

      const calm = start(2, "all fine")
      await again.workflows.startRun(calm, asked())
      const ended = await runOnce(
        again,
        calm.runId,
        ({ standing }) => standing === "done",
        abort,
        "WORKFLOW-001: the other way to be taken",
      )
      assert.equal(standings(ended).sorry, "passed_by")
      assert.equal(standings(ended).end, "done")
    } finally {
      maker.close()
      reader.close()
      other.close()
    }
  },
)

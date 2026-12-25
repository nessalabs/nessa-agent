import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story, waitFor } from "../../src/index.ts"
import { AGENT, appWorld, LONG_TURN } from "../apps.ts"
import { runOnce, says } from "../workflow-parts.ts"

export default story(
  {
    rule: "WORKFLOW-007",
    scenario: "died-during-an-agent",
    needs: ["world.local", "agent.mock"],
    world: appWorld(),
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const workflowId = randomUUID()
    const asked = () => ({ requestId: randomUUID() })
    await owner.workflows.save(
      {
        workflowId,
        ifRevision: 0,
        form: {
          name: "Tidy",
          steps: [
            { stepId: "start", name: "Start", kind: "start" },
            { stepId: "tidy", name: "Tidy up", kind: "agent", text: "Tidy up." },
          ],
          links: [{ from: "start", to: "tidy" }],
        },
      },
      asked(),
    )
    await world.agent(AGENT).queueTurn(LONG_TURN)
    const runId = randomUUID()
    await owner.workflows.startRun({ runId, workflowId, ifRevision: 1 }, asked())
    await waitFor(
      () => world.agent(AGENT).frames(),
      (frames) =>
        frames.some(
          ({ direction, frame }) =>
            direction === "received" &&
            (frame as { method?: unknown }).method === "session/prompt",
        ),
      abort,
      "the agent to begin",
    )
    await world.agent(AGENT).queueTurn(says("All tidy."))
    await world.faults.kill("gateway", "SIGKILL")
    await world.faults.restart("gateway")
    const again = await people.owner.app()
    const done = await runOnce(
      again,
      runId,
      ({ standing }) => standing === "done",
      abort,
      "WORKFLOW-007 died-during-an-agent: the run to go on after a restart",
    )
    const tidied = done.steps.find(({ stepId }) => stepId === "tidy")
    assert.equal(tidied?.gave, JSON.stringify("All tidy."))
    assert.equal(
      (await again.sessions.list({ archived: true })).items.length,
      1,
      "WORKFLOW-007: one session for the step",
    )

    await world.agent(AGENT).queueTurn(LONG_TURN)
    const deleted = randomUUID()
    await again.workflows.startRun({ runId: deleted, workflowId, ifRevision: 1 }, asked())
    const works = await runOnce(
      again,
      deleted,
      ({ steps }) =>
        steps.some(({ stepId, sessionId }) => stepId === "tidy" && sessionId),
      abort,
      "the second run's agent to begin",
    )
    const sessionId = works.steps.find(({ stepId }) => stepId === "tidy")?.sessionId ?? ""
    await waitFor(
      () => again.sessions.get({ sessionId }).catch(() => undefined),
      (view) => view?.messages.length === 1,
      abort,
      "the second agent's chat",
    )
    await again.sessions.delete({ sessionId }, asked())
    const failed = await runOnce(
      again,
      deleted,
      ({ standing }) => standing === "failed",
      abort,
      "WORKFLOW-016 its-chat-is-deleted: the run to say that its agent is gone",
    )
    assert.equal(
      failed.steps.find(({ stepId }) => stepId === "tidy")?.failure,
      "agent_failed",
    )
  },
)

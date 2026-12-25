import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import type { WorkflowForm } from "@nessa/client/internal"
import { story, waitFor } from "../../src/index.ts"
import { newChat, sendText } from "../../src/client-steps.ts"
import { AGENT, appWorld } from "../apps.ts"
import { runOnce, says, uses } from "../workflow-parts.ts"

const SOON_MS = 6_000
const AWAY_MS = 1_500

const tidy = (atMs: number): WorkflowForm => ({
  name: "Tidy",
  starts: { atMs },
  steps: [
    { stepId: "start", name: "Start", kind: "start" },
    { stepId: "tidy", name: "Tidy up", kind: "agent", text: "Tidy up." },
  ],
  links: [{ from: "start", to: "tidy" }],
})

export default story(
  {
    rule: "WORKFLOW-030",
    scenario: "killed-and-started-again",
    needs: ["world.local", "agent.mock"],
    world: appWorld(),
  },
  async ({ world, people, abort }) => {
    const asked = () => ({ requestId: randomUUID() })
    const now = () => world.clock.wallNow()
    const agent = world.agent(AGENT)
    let owner = await people.owner.app()

    const workflowId = randomUUID()
    const dueAtMs = Math.round(now()) + SOON_MS
    await owner.workflows.save(
      { workflowId, ifRevision: 0, form: tidy(dueAtMs) },
      asked(),
    )
    assert.equal((await owner.workflows.get({ workflowId })).nextAtMs, dueAtMs)
    await agent.queueTurn(says("All tidy."))
    await world.faults.kill("gateway", "SIGKILL")
    await waitFor(
      async () => now(),
      (at) => at > dueAtMs + AWAY_MS,
      abort,
      "the due time to pass while Nessa is away",
    )
    await world.faults.restart("gateway")
    owner = await people.owner.app()
    const { items } = await waitFor(
      () => owner.workflows.listRuns({ workflowId }),
      (runs) => runs.items.length > 0,
      abort,
      "WORKFLOW-030 missed-while-away: what was missed to start",
    )
    assert.equal(items[0]?.dueAtMs, dueAtMs)
    const runId = items[0]?.runId ?? ""
    await runOnce(
      owner,
      runId,
      ({ standing }) => standing === "done",
      abort,
      "the run that was missed",
    )
    await world.faults.kill("gateway", "SIGKILL")
    await world.faults.restart("gateway")
    owner = await people.owner.app()

    const { sessionId } = await newChat(owner, {
      agent: AGENT,
      approvalMode: "auto",
    })
    const wakes = Math.round(now()) + SOON_MS
    await agent.queueTurn({
      steps: [
        uses("schedule_message", {
          text: "Is the build done?",
          at: new Date(wakes).toISOString(),
        }),
        uses("schedule_message", {
          text: "Look at the build again.",
          cron: "0 12 1 7 *",
          timeZone: "UTC",
        }),
        { do: "text", chunks: ["I will look again."] },
        { do: "end" },
      ],
    })
    await sendText(owner, sessionId, "Watch the build.")
    const { items: ahead } = await waitFor(
      () => owner.workflows.list({}),
      (list) => list.items.length === 3,
      abort,
      "WORKFLOW-033 checks-in-on-itself: both schedules to be there",
    )
    await waitFor(
      () => owner.sessions.get({ sessionId }),
      ({ messages }) => messages[0]?.status === "completed",
      abort,
      "the agent's own turn to end",
    )
    const again = ahead.find(({ starts }) => starts?.cron === "0 12 1 7 *")
    assert.ok(again?.nextAtMs, "WORKFLOW-029: the person sees when it is next")
    await agent.queueTurn({
      steps: [
        uses("delete_schedule", { scheduleId: again.workflowId }),
        { do: "text", chunks: ["The build is done."] },
        { do: "end" },
      ],
    })
    await world.faults.kill("gateway", "SIGKILL")
    await world.faults.restart("gateway")
    owner = await people.owner.app()
    const chat = await waitFor(
      () => owner.sessions.get({ sessionId }),
      ({ messages }) => messages.length === 2 && messages[1]?.status === "completed",
      abort,
      "WORKFLOW-032 the-next-turn: the message in the agent's own chat",
    )
    assert.match(JSON.stringify(chat.messages[1]), /Is the build done\?/)
    const left = await waitFor(
      () => owner.workflows.list({}),
      (list) => list.items.length === 1,
      abort,
      "WORKFLOW-033 once-and-gone: both schedules to be gone",
    )
    assert.equal(left.items[0]?.workflowId, workflowId)
    assert.equal(left.items[0]?.nextAtMs, undefined)
    assert.equal(
      (await owner.workflows.listRuns({ workflowId })).items.length,
      1,
      "WORKFLOW-030: what had started does not start again",
    )
  },
)

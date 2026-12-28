import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story, waitFor } from "../../src/index.ts"
import { newChat, sendText } from "../../src/client-steps.ts"
import { activity, AGENT, appWorld, installedApp } from "../apps.ts"
import { refusal } from "../conversations.ts"
import { uses } from "../workflow-parts.ts"

const RIGHT = "workflows.change.everywhere"
const PLUGIN = "helper"
const SOON_MS = 6_000

export default story(
  {
    rule: "WORKFLOW-031",
    scenario: "maker-lost-the-right",
    needs: ["world.local", "agent.mock"],
    world: appWorld(),
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const rights = ["sessions.change", "sessions.read", RIGHT]
    const { app } = await installedApp(world, owner, PLUGIN, rights)
    const { sessionId: persons } = await newChat(owner, {
      agent: AGENT,
      approvalMode: "full",
    })
    const reaching = {
      requestId: randomUUID(),
      workflowId: "reach",
      ifRevision: 0,
      form: {
        name: "Reach",
        steps: [
          { stepId: "start", name: "Start", kind: "start" as const },
          {
            stepId: "ask",
            name: "Ask",
            kind: "agent" as const,
            text: "Do this.",
            sessionId: persons,
          },
        ],
        links: [{ from: "start", to: "ask" }],
      },
    }
    assert.equal(
      await refusal(app.workflows.save(reaching)),
      "workflow_session_refused",
      "WORKFLOW-032 only-where-its-maker-may-write",
    )

    const [begin, ask] = reaching.form.steps
    assert.ok(begin && ask)
    const theirs = { ...reaching.form, steps: [begin, { ...ask, text: "Look again." }] }
    await owner.workflows.save(
      { workflowId: "theirs", ifRevision: 0, form: theirs },
      { requestId: randomUUID() },
    )
    assert.equal(
      await refusal(
        app.workflows.save({ ...reaching, workflowId: "theirs", ifRevision: 1 }),
      ),
      "workflow_session_refused",
      "WORKFLOW-032: nor change what a workflow of the person says there",
    )
    const starts = { cron: "0 12 1 7 *", timeZone: "UTC" }
    await app.workflows.save(
      { workflowId: "theirs", ifRevision: 1, form: { ...theirs, starts } },
      { requestId: randomUUID() },
    )
    const moved = await owner.workflows.get({ workflowId: "theirs" })
    assert.ok(moved.nextAtMs, "WORKFLOW-034: a plugin's page can still change the time")
    await owner.workflows.delete({ workflowId: "theirs" }, { requestId: randomUUID() })

    const projectId = (await activity(owner, PLUGIN))?.setup?.projectId
    assert.ok(projectId, "the plugin's own project")
    const { sessionId } = await newChat(app, { agent: AGENT, projectId })
    const at = new Date(Math.round(world.clock.wallNow()) + SOON_MS).toISOString()
    await world.agent(AGENT).queueTurn({
      steps: [
        uses("schedule_message", { text: "Look again.", at }),
        { do: "text", chunks: ["I will look again."] },
        { do: "end" },
      ],
    })
    await sendText(app, sessionId, "Watch the build")
    await waitFor(
      () => owner.workflows.list({}),
      ({ items }) => items.length === 1 && items[0]?.nextAtMs !== undefined,
      abort,
      "the schedule made in the plugin's chat",
    )
    await owner.plugins.setPermission(
      { pluginId: PLUGIN, permission: RIGHT, on: false },
      { requestId: randomUUID() },
    )
    await waitFor(
      () => owner.workflows.list({}),
      ({ items }) => items[0]?.off === "not_allowed",
      abort,
      "WORKFLOW-031: the schedule to end with the plugin's right",
    )
    const { messages, pending } = await owner.sessions.get({ sessionId })
    assert.equal(messages.length + pending.length, 1)
  },
)

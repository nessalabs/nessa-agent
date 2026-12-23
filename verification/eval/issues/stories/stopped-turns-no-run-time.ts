import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { nessaClient, story, waitFor } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { waitForBrief } from "../turns.ts"
import { LEAD_AGENT, agentWorld } from "../world.ts"
import { WITH_WINDOW, openTasks, ownerWindow, row } from "../window/issues-view.ts"
import { newChat, sendText, stopTurnOf } from "../../src/client-steps.ts"

const RUN_TIME = /^(\d+m \d{2}s|\d+h \d{2}m)$/

export default story(
  {
    rule: "ILEAD-007",
    scenario: "stopped-turns-show-no-run-time",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people, agents, abort }) => {
    const { executionTargets } = await nessaClient()
    const agent = agents[LEAD_AGENT]
    const leadId = randomUUID()
    const title = "Stopped lead shows no run time"
    await asApp(people, async (client) => {
      await newChat(client, { conversationId: leadId, agent: LEAD_AGENT })
      const created = (
        await client.calls.issues.create({
          projectId: "default",
          title,
          leadThreadId: leadId,
        })
      ).issue
      await waitForBrief(client, leadId, created, abort)
      await agent.queueTurn({
        steps: [
          { do: "text", chunks: ["Working until stopped."] },
          { do: "wait-cancel" },
        ],
      })
      await sendText(client, leadId, "Run until stopped")
      await waitFor(
        async () =>
          (await client.calls.sessions.list()).conversations.find(
            (each) => each.conversationId === leadId,
          ),
        (found) => found?.runningSinceMs !== undefined,
        abort,
        "lead turn to appear running",
      )
    })

    const window = await ownerWindow(people)
    const page = window.page
    await openTasks(page)
    await row(page, title).waitFor({ timeout: 15_000 })
    await row(page, title).click()
    const owner = page.locator(".issues-page .issue-owner")
    await owner.waitFor({ timeout: 10_000 })
    const clock = owner.locator(".issue-owner-lead .issue-owner-state").first()
    await waitFor(
      async () => (await clock.innerText().catch(() => "")).trim(),
      (text) => RUN_TIME.test(text),
      abort,
      "lead run time to appear before stopping",
    )

    await asApp(people, async (client) => {
      const view = await client.calls.sessions.get({ conversationId: leadId })
      const running = view.messages.find((turn) => turn.status === "running")
      const target = executionTargets(view).find(
        (candidate) => candidate.executionId === running?.executionId,
      )
      assert.ok(target, "running turn target not found")
      await stopTurnOf(client, target)
    })

    await waitFor(
      async () => (await clock.innerText().catch(() => "")).trim(),
      (text) => !RUN_TIME.test(text),
      abort,
      "run time to disappear after stopping lead turn",
    )
    assert.deepEqual(window.errors(), [])
  },
)

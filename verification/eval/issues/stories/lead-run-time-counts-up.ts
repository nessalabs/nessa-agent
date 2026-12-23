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
    scenario: "lead-run-time-counts-up",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people, agents, abort }) => {
    const { executionTargets } = await nessaClient()
    const agent = agents[LEAD_AGENT]
    const leadId = randomUUID()
    const title = "Lead run time counts up"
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
          {
            do: "plan",
            entries: [
              { content: "Step 1", priority: "medium", status: "completed" },
              { content: "Step 2", priority: "medium", status: "in_progress" },
              { content: "Step 3", priority: "medium", status: "pending" },
            ],
          },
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
        "lead turn to appear running with runningSinceMs",
      )
    })

    const window = await ownerWindow(people)
    const page = window.page
    try {
      await openTasks(page)
      await row(page, title).waitFor({ timeout: 15_000 })
      await row(page, title).click()
      const owner = page.locator(".issues-page .issue-owner")
      await owner.waitFor({ timeout: 10_000 })
      const clock = owner.locator(".issue-owner-lead .issue-owner-state").first()
      const first = await waitFor(
        async () => (await clock.innerText().catch(() => "")).trim(),
        (text) => RUN_TIME.test(text),
        abort,
        "owner row to show lead run time",
      )
      const later = await waitFor(
        async () => (await clock.innerText().catch(() => "")).trim(),
        (text) => RUN_TIME.test(text) && text !== first,
        abort,
        `lead run time to count up past ${first}`,
      )
      assert.notEqual(later, first)
      assert.deepEqual(window.errors(), [])
    } finally {
      await asApp(people, async (client) => {
        const view = await client.calls.sessions.get({ conversationId: leadId })
        const running = view.messages.find((turn) => turn.status === "running")
        const target = executionTargets(view).find(
          (candidate) => candidate.executionId === running?.executionId,
        )
        if (target) await stopTurnOf(client, target)
      })
    }
  },
)

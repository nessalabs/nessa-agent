import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { nessaClient, story, waitFor } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { waitForBrief } from "../turns.ts"
import { LEAD_AGENT, agentWorld } from "../world.ts"
import { WITH_WINDOW, openTasks, ownerWindow, row } from "../window/issues-view.ts"
import { newChat, sendText, stopTurnOf } from "../../src/client-steps.ts"

export default story(
  {
    rule: "ILEAD-007",
    scenario: "helper-shows-its-plan-progress",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people, agents, abort }) => {
    const { executionTargets } = await nessaClient()
    const agent = agents[LEAD_AGENT]
    const leadId = randomUUID()
    const helperId = randomUUID()
    const title = "Helper shows plan progress"
    await asApp(people, async (client) => {
      await newChat(client, { conversationId: leadId, agent: LEAD_AGENT })
      await newChat(client, { conversationId: helperId, agent: LEAD_AGENT })
      const created = (
        await client.calls.issues.create({
          projectId: "default",
          title,
          leadThreadId: leadId,
        })
      ).issue
      await waitForBrief(client, leadId, created, abort)
      const current = await client.calls.issues.get({ issue: created.issueId })
      await client.calls.issues.setHelper({
        issue: created.issueId,
        version: current.issue.version,
        threadId: helperId,
        helping: true,
      })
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
          { do: "text", chunks: ["Helper working on plan."] },
          { do: "wait-cancel" },
        ],
      })
      await sendText(client, helperId, "Run helper plan")
      const listed = await waitFor(
        async () =>
          (await client.calls.sessions.list()).conversations.find(
            (each) => each.conversationId === helperId,
          ),
        (found) => found?.plan !== undefined,
        abort,
        "helper plan to appear in conversation.list",
      )
      assert.equal(listed?.plan?.completed, 1)
      assert.equal(listed?.plan?.total, 3)
    })

    const window = await ownerWindow(people)
    const page = window.page
    try {
      await openTasks(page)
      await row(page, title).waitFor({ timeout: 15_000 })
      await row(page, title).click()
      const owner = page.locator(".issues-page .issue-owner")
      await owner.waitFor({ timeout: 10_000 })
      await owner.locator(".issue-helpers-sum").click()
      const steps = owner.locator(".issue-helper-steps").first()
      await waitFor(
        async () => (await steps.innerText().catch(() => "")).trim(),
        (text) => text === "1/3",
        abort,
        "helper row to show 1/3",
      )
      const meter = await steps.getByRole("meter").getAttribute("aria-valuetext")
      assert.equal(meter, "1 of 3 steps done")
      assert.deepEqual(window.errors(), [])
    } finally {
      await asApp(people, async (client) => {
        const view = await client.calls.sessions.get({ conversationId: helperId })
        const running = view.messages.find((turn) => turn.status === "running")
        const target = executionTargets(view).find(
          (candidate) => candidate.executionId === running?.executionId,
        )
        if (target) await stopTurnOf(client, target)
      })
    }
  },
)

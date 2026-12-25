import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import type { WorkflowForm } from "@nessa/client/internal"
import { story, waitFor } from "../../src/index.ts"
import { closeSettings, openSettings } from "../../src/window-settings.ts"
import { activity, AGENT, appWorld } from "../apps.ts"
import { answerSetup, pressAdd } from "../pages/apps.ts"

const WORKFLOWS = "workflows"
const WORDS = "When a refund is over $50, ask me first."

const OVER_50 = "({ start }) => start.amount > 50"

const WRITTEN: WorkflowForm = {
  name: "Refunds",
  steps: [
    { stepId: "start", name: "Start", kind: "start" },
    { stepId: "big", name: "Check", kind: "if", text: "it is over $50", code: OVER_50 },
    { stepId: "ask", name: "Ask me", kind: "ask", text: "Pay it back?" },
    { stepId: "end", name: "Stop here", kind: "stop" },
  ],
  links: [
    { from: "start", to: "big" },
    { from: "big", to: "ask", when: "yes" },
    { from: "big", to: "end", when: "no" },
    { from: "ask", to: "end", when: "yes" },
    { from: "ask", to: "end", when: "no" },
  ],
}

const uses = (tool: string, args: Record<string, unknown>, save: string) => ({
  do: "tool",
  title: tool,
  call: { server: "nessa-workflows", tool, arguments: args },
  save,
})

export default story(
  {
    rule: "WORKFLOW-026",
    scenario: "written-in-the-window",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.host"],
    world: appWorld(),
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const shipped = (await owner.plugins.listCatalog()).items.find(
      (app) => app.pluginId === WORKFLOWS,
    )
    assert.ok(shipped, "WORKFLOW-017 ships-with-nessa")
    const opened = await people.owner.window("chromium", { host: "desktop" })
    const { page } = opened
    await page.setViewportSize({ width: 1600, height: 900 })
    await openSettings(page, abort, "Plugins")
    await pressAdd(page, WORKFLOWS, shipped.digest)
    await page
      .locator('[data-setup-critical="workflows.change.everywhere"]')
      .getByRole("switch")
      .click()
    await answerSetup(page, abort, WORKFLOWS, true)
    await waitFor(
      () => activity(owner, WORKFLOWS),
      (app) => app?.setup?.step === "live",
      abort,
      "Workflows to be set up",
    )
    await owner.plugins.setPinned(
      { pluginId: WORKFLOWS, sidebar: true },
      { requestId: randomUUID() },
    )
    await closeSettings(page, abort)
    await page.locator(".sidebar-mounted-app").filter({ hasText: "Workflows" }).click()
    const app = page
      .frameLocator(`iframe[data-mounted-app-frame="${WORKFLOWS}"]`)
      .frameLocator("iframe")

    await app.getByRole("button", { name: "Start from nothing" }).click()
    const { items } = await waitFor(
      () => owner.workflows.list({}),
      (list) => list.items.length === 1,
      abort,
      "WORKFLOW-026 saved-first: the workflow to be saved",
    )
    const { workflowId = "", revision: ifRevision = 0 } = items[0] ?? {}

    await world.agent(AGENT).queueTurn({
      steps: [
        uses("read_workflow", { workflowId }, "read"),
        uses(
          "try_script",
          { code: OVER_50, start: { amount: 84 }, decides: true },
          "tried",
        ),
        uses("save_workflow", { workflowId, ifRevision, workflow: WRITTEN }, "saved"),
        { do: "text", chunks: ["It asks you when a refund is over $50. Press Run."] },
        { do: "end" },
      ],
    })
    await app.getByRole("textbox", { name: "What should happen" }).fill(WORDS)
    await app.getByRole("button", { name: "Ask an agent to write it" }).click()
    await app.getByText("Press Run.").waitFor()
    await app.locator('[data-step="ask"]').waitFor()
    const { form, gaps } = await owner.workflows.get({ workflowId })
    assert.deepEqual([form, gaps], [WRITTEN, []], "WORKFLOW-023 an-agent-writes-one")

    await app.getByRole("button", { name: "Run", exact: true }).click()
    const { items: runs } = await waitFor(
      () => owner.workflows.listRuns({ workflowId }),
      (list) => list.items.length === 1,
      abort,
      "the person's run",
    )
    const run = await owner.workflows.getRun({ runId: runs[0]?.runId ?? "" })
    assert.equal(run.revision, ifRevision + 1)

    await app.getByRole("button", { name: "Build" }).click()
    await app.getByRole("button", { name: "Open its chat" }).click()
    await page.getByText(WORDS).first().waitFor()
    assert.deepEqual(opened.errors(), [])
  },
)

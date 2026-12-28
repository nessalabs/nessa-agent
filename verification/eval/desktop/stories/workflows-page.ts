import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story, waitFor } from "../../src/index.ts"
import { closeSettings, openSettings } from "../../src/window-settings.ts"
import { activity, AGENT, appWorld, LONG_TURN } from "../apps.ts"
import { answerSetup, pressAdd } from "../pages/apps.ts"
import { says } from "../workflow-parts.ts"

const WORKFLOWS = "workflows"

export default story(
  {
    rule: "WORKFLOW-019",
    scenario: "built-and-run-in-the-window",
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
    await page.evaluate(() =>
      window.localStorage.setItem("nessa.desktop.workspace-layout", "issues"),
    )
    await page.reload()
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
    await page
      .locator(".issues-side")
      .getByText("Workflows", { exact: true })
      .first()
      .click()
    const app = page
      .frameLocator(`iframe[data-mounted-app-frame="${WORKFLOWS}"]`)
      .frameLocator("iframe")

    const pick = app.getByRole("dialog", { name: "Add a step" })
    const box = app.getByRole("textbox", { name: "What should happen" })
    await box.waitFor()
    assert.equal(
      await app.getByRole("heading", { name: "What should run by itself?" }).count(),
      1,
      "WORKFLOW-035 nothing-yet",
    )
    await app.getByRole("button", { name: /^Check refunds/ }).click()
    assert.match(
      await box.inputValue(),
      /^When I press Run/,
      "WORKFLOW-035 an-example-fills-the-box",
    )
    assert.deepEqual(
      (await owner.workflows.list({})).items,
      [],
      "WORKFLOW-035 an example sends nothing",
    )
    await app.getByRole("button", { name: "Build it yourself" }).click()
    await app.locator('[data-step="start"] .port').click()
    await pick.getByRole("button", { name: "Ask an agent" }).click()
    const card = app.getByRole("dialog", { name: "Step" })
    await card.getByRole("textbox", { name: "Name" }).fill("Write a reply")
    await card.locator("textarea").fill("Say hello.")
    const { items } = await waitFor(
      () => owner.workflows.list({}),
      (list) => list.items.length === 1,
      abort,
      "WORKFLOW-019 saves-itself: the workflow to be saved",
    )
    const workflowId = items[0]?.workflowId ?? ""
    await waitFor(
      () => owner.workflows.get({ workflowId }),
      ({ form }) => form.steps.some(({ text }) => text === "Say hello."),
      abort,
      "WORKFLOW-019 saves-itself: what was typed to be saved",
    )
    await card.getByRole("button", { name: "Close" }).click()

    await app.locator('[data-step="agent1"] .port').click()
    await pick.getByRole("button", { name: "Ask me" }).click()
    await card.locator("textarea").fill("Send it?")
    await card.getByRole("button", { name: "Close" }).click()
    await app.getByRole("button", { name: "2 missing" }).waitFor()
    await app.getByRole("button", { name: "Run", exact: true }).click()
    await app.getByRole("dialog", { name: "What is missing" }).waitFor()
    assert.deepEqual(
      (await owner.workflows.listRuns({ workflowId })).items,
      [],
      "WORKFLOW-019 gaps-block-run",
    )
    await page.keyboard.press("Escape")
    for (const way of ["yes", "no"]) {
      await app.locator(`[data-step="ask1"] [data-exit="${way}"]`).click()
      await pick.getByRole("button", { name: "Stop here" }).click()
      await card.getByRole("button", { name: "Close" }).click()
    }
    await app.getByRole("button", { name: /missing/ }).waitFor({ state: "hidden" })

    await world.agent(AGENT).queueTurn(says("Hello, Maya."))
    await app.getByRole("button", { name: "Run", exact: true }).click()
    await app.getByText("It's your turn").waitFor()
    const size = page.viewportSize()!
    await page.setViewportSize({ ...size, height: 500 })
    await app.getByRole("button", { name: "Read all" }).click()
    await page.setViewportSize(size)
    await app.getByRole("button", { name: "Answer" }).click()
    await card.getByText("Hello, Maya.").waitFor()
    await card.getByRole("button", { name: "Yes" }).click()
    await app.getByRole("button", { name: "Run again" }).waitFor()
    const [run] = (await owner.workflows.listRuns({ workflowId })).items
    assert.equal(run?.standing, "done", "WORKFLOW-021 answered-in-the-page")

    await app.locator('[data-step="agent1"]').click()
    await card.getByText("Hello, Maya.").waitFor()
    await card.getByRole("button", { name: "Close" }).click()

    await world.agent(AGENT).queueTurn(LONG_TURN)
    await app.getByRole("button", { name: "Run again" }).click()
    await app.getByRole("button", { name: "Stop", exact: true }).waitFor()
    await app.locator('[data-step="agent1"]').click()
    const setUp = await activity(owner, WORKFLOWS)
    assert.ok(setUp?.setup?.projectId)
    assert.deepEqual(
      (await owner.sessions.list({})).items.map(({ title, projectId }) => ({
        title,
        projectId,
      })),
      [{ title: "Say hello.", projectId: setUp.setup.projectId }],
      "WORKFLOW-036 in-the-plugins-project",
    )
    await card.getByRole("button", { name: "Open its chat" }).click()
    const front = page.getByRole("tab", { selected: true })
    await waitFor(
      () => front.first().textContent(),
      (shown) => shown?.includes("Say hello.") === true,
      abort,
      "WORKFLOW-036 opened-from-the-page",
    )
    await page.getByRole("tab", { name: "Workflows" }).click()
    await app.getByRole("button", { name: "Stop", exact: true }).click()
    await app.getByRole("button", { name: "Run again" }).waitFor()

    await app.getByRole("button", { name: "Build" }).click()
    await app.locator('[data-step="start"]').click()
    const often = card.getByRole("combobox", { name: "When it starts" })
    await often.selectOption({ label: "Weekdays" })
    await card.getByLabel("Time", { exact: true }).fill("07:30")
    await card.getByText(/^Next: .*7:30/).waitFor()
    const { form, nextAtMs } = await owner.workflows.get({ workflowId })
    assert.equal(form.starts?.cron, "30 7 * * 1-5", "WORKFLOW-034 set-in-the-window")
    assert.ok(nextAtMs)
    await app.getByText("Every weekday at 7:30").first().waitFor()
    await often.selectOption({ label: "When I press Run" })
    await waitFor(
      () => owner.workflows.get({ workflowId }),
      (kept) => kept.form.starts === undefined && kept.nextAtMs === undefined,
      abort,
      "WORKFLOW-034: the time to be taken away",
    )

    const name = app.getByRole("button", { name: "My workflow", exact: true })
    const menu = app.getByRole("dialog", { name: "Workflows" })
    await name.click()
    await menu.getByRole("button", { name: "New workflow" }).click()
    await app.getByRole("button", { name: "My workflow 2", exact: true }).click()
    await menu.getByRole("button", { name: /^My workflow When you press Run/ }).click()
    await waitFor(
      () => name.count(),
      (count) => count === 1,
      abort,
      "WORKFLOW-035 names-and-switches",
    )
    await name.click()
    await menu.waitFor()
    await name.click()
    await menu.waitFor({ state: "hidden" })
    assert.deepEqual(opened.errors(), [])
  },
)

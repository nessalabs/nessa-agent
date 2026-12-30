import assert from "node:assert/strict"
import { story, waitFor } from "../../src/index.ts"
import { closeSettings, openSettings } from "../../src/window-settings.ts"
import { AGENT, activity, appWorld } from "../apps.ts"
import { answerSetup, pressAdd } from "../pages/apps.ts"

const EXPERIMENTS = "experiments"
const PLAN_FILE = "plan.md"
const GOAL = "Answer more questions correctly."
const PLAN = {
  metric: { name: "Answered correctly", unit: "%", better: "up" },
  target: 80,
  areas: [{ id: "prompt", name: "Instructions", idea: "Spell out the rules." }],
}

const write = (key: string, value: unknown) => ({
  do: "tool",
  title: "Write a record",
  call: {
    server: "nessa-records",
    tool: "write_record",
    arguments: { key, value },
  },
})
const end = { do: "end" }

export default story(
  {
    rule: "EXPERIMENTS-001",
    scenario: "goal-to-stopped-experiment",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.host"],
    world: appWorld(),
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const agent = world.agent(AGENT)
    const shipped = (await owner.plugins.listCatalog()).items.find(
      (app) => app.pluginId === EXPERIMENTS,
    )
    assert.ok(shipped, "EXPERIMENTS-001 ships-with-nessa")

    const next = (steps: readonly unknown[]) =>
      waitFor(
        () =>
          agent.queueTurn({ steps }).then(
            () => true,
            () => false,
          ),
        Boolean,
        abort,
        "EXPERIMENTS-001: the turn queued before to be played",
      )

    const opened = await people.owner.window("chromium", { host: "desktop" })
    const { page } = opened
    await page.setViewportSize({ width: 1440, height: 1000 })
    await page.evaluate(() =>
      window.localStorage.setItem("nessa.desktop.workspace-layout", "issues"),
    )
    await page.reload()
    await openSettings(page, abort, "Plugins")
    await pressAdd(page, EXPERIMENTS, shipped.digest)
    await answerSetup(page, abort, EXPERIMENTS, true)
    await waitFor(
      () => activity(owner, EXPERIMENTS),
      (app) => app?.setup?.step === "live",
      abort,
      "Experiments to be set up",
    )
    await closeSettings(page, abort)

    await page.locator(`.issues-side [data-app-glyph="${EXPERIMENTS}"]`).waitFor()
    await page
      .locator(".issues-side")
      .getByText("Experiments", { exact: true })
      .first()
      .click()
    const home = page
      .locator(`[data-app-home="${EXPERIMENTS}"]`)
      .frameLocator(`iframe[data-mounted-app-frame="${EXPERIMENTS}"]`)
      .frameLocator("iframe")
      .first()
    const app = page
      .locator("[data-app-view]:not([hidden])")
      .frameLocator(`iframe[data-mounted-app-frame="${EXPERIMENTS}"]`)
      .frameLocator("iframe")
      .first()
    const press = (name: string) =>
      app.getByRole("button", { name, exact: true }).first().click()

    await home.getByRole("textbox", { name: "The goal" }).fill(GOAL)
    await agent.queueTurn({ steps: [end] })
    await home.getByRole("button", { name: "Start", exact: true }).click()
    const { items: conversations } = await waitFor(
      () => owner.sessions.list(),
      (list) => list.items.length === 1,
      abort,
      "the lead's chat to be made",
    )
    const lead = conversations[0].sessionId
    const [first] = (await owner.sessions.get({ sessionId: lead })).messages
    const id = /experiments\/([0-9a-f]{8})\/questions/.exec(first.userText)?.[1]
    assert.ok(id, "EXPERIMENTS-001 lead-told-the-goal: with the record keys to use")
    assert.ok(first.userText.includes(GOAL))
    const at = `experiments/${id}`

    const again = app.getByRole("button", { name: "Ask again", exact: true })
    await again.waitFor()
    await agent.queueTurn({
      steps: [
        { do: "write", path: PLAN_FILE, text: "# What we want\n\nMore right answers.\n" },
        {
          do: "tool",
          title: "Show the plan",
          call: {
            server: "nessa-agents",
            tool: "publish_file",
            arguments: { path: PLAN_FILE },
          },
          save: "shown",
        },
        write(`${at}/plan`, PLAN),
        write(`${at}/document`, {
          artifact: "${shown.artifactId}",
          about: "Clearer instructions first.",
        }),
        write(`${at}/questions/1`, { text: "Which set?", options: ["Both"] }),
        end,
      ],
    })
    await again.click()
    await app.getByRole("combobox", { name: "Answer: Which set?" }).click()
    await app.getByRole("option", { name: "Both" }).click()
    await next([end])
    await press("Answer")
    await app.getByRole("button", { name: /^Plan: / }).click()
    await page.getByText("More right answers.").first().waitFor()
    assert.equal(await page.locator("[data-app-view]:not([hidden])").count(), 0)
    await page
      .getByRole("tab", { name: GOAL.replace(".", "") })
      .first()
      .click()

    const thread = "${thread.threadId}"
    await next([
      write(`${at}/plan`, {
        ...PLAN,
        baseline: { score: 62, saw: { answer: "In the app." } },
      }),
      write(`${at}/runs/1`, {
        outcome: "kept",
        summary: "Ask which order",
        reason: "Up 6 points.",
        startedAt: "2026-12-01T10:00:00Z",
        settledAt: "2026-12-01T10:05:00Z",
        score: 68,
        area: "prompt",
        agent: "wren",
        saw: { answer: "Which of the two?" },
      }),
      write(`${at}/runs/2`, {
        outcome: "running",
        summary: "Quote the policy",
        startedAt: "2026-12-01T10:06:00Z",
        area: "prompt",
        agent: "wren",
        parent: 1,
      }),
      write(`${at}/pieces/1`, {
        name: "The same question",
        html: "<p id=a></p><script>a.textContent = run.saw.answer</script>",
      }),
      { do: "pause", ms: 2_000 },
      {
        do: "tool",
        title: "Start a helper",
        call: {
          server: "nessa-agents",
          tool: "create_thread",
          arguments: { message: "Try the instructions.", access: "auto" },
        },
        save: "thread",
      },
      write(`${at}/agents/wren`, {
        name: "Wren",
        brief: "Tries clearer instructions",
        since: "2026-12-01T10:00:00Z",
        area: "prompt",
        run: 2,
        chat: thread,
      }),
      { do: "wait-cancel" },
    ])
    await press("Start experiment")
    await next([{ do: "wait-cancel" }])
    await app.getByText("Ask which order").first().waitFor()
    await app
      .frameLocator('iframe[title="The same question: Run 1"]')
      .getByText("Which of the two?")
      .waitFor()

    const running = async () =>
      (await owner.sessions.list()).items.filter((each) => each.running).length
    await waitFor(
      running,
      (count) => count === 2,
      abort,
      "EXPERIMENTS-002: the lead and its helper to work",
    )
    await app.getByText("2 at work", { exact: true }).waitFor()
    await press("Stop")
    await press("Stop it")
    await app.getByText(/^Finished/).waitFor()
    assert.equal(await running(), 0, "EXPERIMENTS-002 stops-every-agent")
    await app.getByRole("tab", { name: /Runs/ }).click()
    await app.getByText("Stopped", { exact: true }).waitFor()

    await press("Chat")
    await waitFor(
      () => page.locator("[data-pane-focused] .desktop-composer").count(),
      (count) => count === 1,
      abort,
      "EXPERIMENTS-001: the lead's chat to open",
    )
    assert.equal(await page.getByRole("dialog").count(), 0)
    assert.deepEqual(opened.errors(), [])
  },
)

import { randomUUID } from "node:crypto"
import { join } from "node:path"
import { connectClient, waitFor } from "../lib/gateway-stack.mjs"
import { css, keys, names } from "../lib/selectors.mjs"
import { INSTANCE, closeSettings, dock } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "mockAgentSwitches",
  default: 1,
  what: "Settings › Advanced › Mock agents: the switch for the conversation's agent stores its mock on the gateway, the row says it applies after a restart while agents.list still reports the source this run started from and the composer chip does not say Mock; the tab's Restart restarts the gateway in the same process, after which agents.list reports the agent started from its mock (or the mock missing) and the row says so; a retry of one request id is answered applied once; agents.applyLaunchSources restarts, a retry of it before the restart begins is answered restarting too, and it restarts it back onto its own program, and the row reads that again when the window regains focus",
  after: 903,
}

const listed = async (client, agent) => {
  const now = await client.agents.list()
  return {
    stored: now.launchSources.find((each) => each.agent === agent)?.source,
    started: now.agents.find((each) => each.agent === agent)?.launchSource,
  }
}

/**
 * The gateway starts itself again after `trigger`; the run's client is
 * connected again once the window can read. Resolves whether it came back.
 */
async function restarted(run, trigger) {
  let back = false
  await run.restartConsole.during(run.opened, async () => {
    run.restarts += 1
    await trigger()
    run.client.close()
    if (!(await run.restartConsole.readable(60_000))) return false
    run.client = await connectClient(run.stack.gateway, INSTANCE, "panel")
    back = true
    return true
  })
  return back
}

/**
 * mockAgents: the stored launch source is the gateway's, read once at its
 * start. The window stores a choice, says it waits for a restart, and asks
 * the gateway itself to start again; the started source then follows.
 */
export default async function mockAgentsStep(run, _step, failures) {
  const first = (await run.client.agents.list()).agents[0]
  if (!first) {
    failures.push(`mockAgents: agents.list configures no agent`)
    return
  }
  const agent = first.agent
  const page = run.page
  const row = page.locator(`[data-setting="${agent}-launch-source"]`)
  const toggle = row.locator('[role="switch"]')
  const restart = page.locator('[data-action="apply-launch-sources"]')
  const says = (text) =>
    waitFor(async () => ((await row.textContent()) ?? "").includes(text), 15_000)
  await run.exclusive(async () => {
    try {
      if (first.launchSource !== "default")
        failures.push(`mockAgents: ${agent} started from ${first.launchSource}`)
      if (!(await page.$(css.settings))) await page.keyboard.press(keys.settings)
      await page.locator(css.settingsCategory, { hasText: names.advanced }).click()
      await page.locator(css.settingsTab, { hasText: "Mock agents" }).click()
      await toggle.waitFor({ timeout: 15_000 })
      if ((await toggle.getAttribute("aria-checked")) !== "false")
        failures.push(`mockAgents: ${agent}'s mock switch starts on`)
      await toggle.click()
      if (
        !(await waitFor(
          async () => (await listed(run.client, agent)).stored === "mock",
          10_000,
        ))
      )
        failures.push(
          `mockAgents: the switch did not store ${agent}'s mock on the gateway`,
        )
      if (!(await says("Mock after restart")))
        failures.push(
          `mockAgents: ${agent}'s row does not say its mock waits for a restart`,
        )
      if ((await listed(run.client, agent)).started !== "default")
        failures.push(
          `mockAgents: agents.list moved ${agent}'s started source before a restart`,
        )
      if (run.evidence)
        await page
          .screenshot({ path: join(run.evidence, `mock-agents-${run.engine}.png`) })
          .catch(() => {})

      const back = await restarted(run, async () => {
        await restart.click()
        await waitFor(
          async () =>
            ((await row.textContent()) ?? "").match(/Mock not found|Running the mock/),
          60_000,
        )
      })
      if (!back) {
        const said = run.stack.gateway.log?.() ?? ""
        failures.push(
          `mockAgents: the gateway did not come back after Restart:\n${said.slice(-3000)}`,
        )
        return
      }
      const after = await listed(run.client, agent)
      if (after.started !== "mock" && after.started !== "mockMissing")
        failures.push(`mockAgents: after Restart ${agent} started from ${after.started}`)
      if (!(await says(after.started === "mock" ? "Running the mock" : "Mock not found")))
        failures.push(`mockAgents: ${agent}'s row does not say what it started from`)

      const attempt = randomUUID()
      const once = await run.client.agents.setLaunchSource(agent, "default", attempt)
      const again = await run.client.agents.setLaunchSource(agent, "default", attempt)
      if (once.applied !== true || again.applied !== false)
        failures.push(
          `mockAgents: one request id was answered applied ${once.applied} then ${again.applied}`,
        )
      let answer
      let retried
      if (
        !(await restarted(run, async () => {
          const command = randomUUID()
          answer = await run.client.agents.applyLaunchSources(command)
          retried = await run.client.agents.applyLaunchSources(command)
        }))
      ) {
        failures.push(
          `mockAgents: the gateway did not come back after applyLaunchSources`,
        )
        return
      }
      if (answer?.restarting !== true)
        failures.push(`mockAgents: applyLaunchSources answered ${JSON.stringify(answer)}`)
      if (retried?.restarting !== true)
        failures.push(
          `mockAgents: a retry of the held restart answered ${JSON.stringify(retried)}`,
        )
      if ((await listed(run.client, agent)).started !== "default")
        failures.push(`mockAgents: ${agent} did not start from its own program again`)
      const nothing = await run.client.agents.applyLaunchSources(randomUUID())
      if (nothing.restarting !== false)
        failures.push(`mockAgents: applyLaunchSources restarted with nothing owed`)
      await page.evaluate(() => window.dispatchEvent(new Event("focus")))
      if (
        !(await waitFor(
          async () =>
            (await toggle.getAttribute("aria-checked")) === "false" &&
            (await page.locator('[data-setting="launch-source-restart"]').count()) === 0,
          15_000,
        ))
      )
        failures.push(
          `mockAgents: the row did not read the gateway's choice again on focus`,
        )
    } finally {
      const now = await listed(run.client, agent).catch(() => ({}))
      if (now.stored !== "default")
        await run.client.agents
          .setLaunchSource(agent, "default", randomUUID())
          .catch(() => {})
      if (now.started !== undefined && now.started !== "default")
        await restarted(run, () => run.client.agents.applyLaunchSources(randomUUID()))
      await closeSettings(page).catch(() => {})
    }
  })
  const label =
    (await dock(page)
      .locator(css.modelChip)
      .textContent()
      .catch(() => "")) ?? ""
  if (label.includes("Mock"))
    failures.push(
      `mockAgents: the composer chip says Mock for an agent on its own program`,
    )
}

import { randomUUID } from "node:crypto"
import { join } from "node:path"
import { waitFor } from "../lib/gateway-stack.mjs"
import { css, keys, names } from "../lib/selectors.mjs"
import { closeSettings, dock } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "mockAgentSwitches",
  default: 1,
  what: "Settings › Advanced › Mock agents: the switch for the conversation's agent stores its mock on the gateway, the row says it applies after a restart while agents.list still reports the source this run started from and the composer chip does not say Mock, a retry of one request id is answered applied once, and the row reads the gateway's choice again when the window regains focus",
  after: 903,
}

const stored = async (client, agent) =>
  (await client.agents.list()).launchSources.find((each) => each.agent === agent)?.source

/**
 * mockAgents: the stored launch source is the gateway's, read once at its
 * start. The window stores a choice, says it waits for a restart, and shows
 * the running source unchanged until then.
 */
export default async function mockAgentsStep(run, step, failures) {
  const client = run.client
  const listed = await client.agents.list()
  const row = listed.agents[0]
  if (!row) {
    failures.push(`${step}: agents.list configures no agent`)
    return
  }
  const agent = row.agent
  for (const each of listed.agents)
    if (!listed.launchSources.some((choice) => choice.agent === each.agent))
      failures.push(`${step}: agents.list has no stored launch source for ${each.agent}`)
  if (row.launchSource !== "default")
    failures.push(
      `${step}: ${agent} started from ${row.launchSource}, not its own program`,
    )
  const page = run.page
  const toggle = page.locator(`[data-setting="${agent}-launch-source"] [role="switch"]`)
  const detail = page.locator(`[data-setting="${agent}-launch-source"]`)
  try {
    if (!(await page.$(css.settings))) await page.keyboard.press(keys.settings)
    await page.locator(css.settingsCategory, { hasText: names.advanced }).click()
    await page.locator(css.settingsTab, { hasText: "Mock agents" }).click()
    await toggle.waitFor({ timeout: 15_000 })
    if ((await toggle.getAttribute("aria-checked")) !== "false")
      failures.push(`${step}: ${agent}'s mock switch starts on`)
    await toggle.click()
    if (!(await waitFor(async () => (await stored(client, agent)) === "mock", 10_000)))
      failures.push(`${step}: the switch did not store ${agent}'s mock on the gateway`)
    if (
      !(await waitFor(
        async () => ((await detail.textContent()) ?? "").includes("Mock after restart"),
        10_000,
      ))
    )
      failures.push(`${step}: ${agent}'s row does not say its mock waits for a restart`)
    if (run.evidence)
      await page
        .screenshot({ path: join(run.evidence, `mock-agents-${run.engine}.png`) })
        .catch(() => {})
    const now = await client.agents.list()
    if (now.agents.find((each) => each.agent === agent)?.launchSource !== "default")
      failures.push(
        `${step}: agents.list moved ${agent}'s started source before a restart`,
      )

    const attempt = randomUUID()
    const first = await client.agents.setLaunchSource(agent, "default", attempt)
    const again = await client.agents.setLaunchSource(agent, "default", attempt)
    if (first.applied !== true || again.applied !== false)
      failures.push(
        `${step}: one request id was answered applied ${first.applied} then ${again.applied}`,
      )
    await page.evaluate(() => window.dispatchEvent(new Event("focus")))
    if (
      !(await waitFor(
        async () => (await toggle.getAttribute("aria-checked")) === "false",
        10_000,
      ))
    )
      failures.push(`${step}: the row did not read the gateway's choice again on focus`)
  } finally {
    if ((await stored(client, agent).catch(() => undefined)) !== "default")
      await client.agents.setLaunchSource(agent, "default", randomUUID()).catch(() => {})
    await closeSettings(page).catch(() => {})
  }
  const chip = dock(page).locator(css.modelChip)
  const label = (await chip.textContent().catch(() => "")) ?? ""
  if (label.includes("Mock"))
    failures.push(
      `${step}: the composer chip says Mock for an agent started on its own program`,
    )
}

import { css } from "../lib/selectors.mjs"
import { dock } from "../lib/stress-shared.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "agentsDescribes",
  default: 1,
  what: "agents.describe names every agent agents.list configures, each once and in descriptor order, and the window's model picker lists each configured agent's catalog provider, never under another agent's described name",
  after: 902,
}

/**
 * agentsDescribe: the gateway describes every agent its build knows, and the
 * window reads agent names from that answer alone: the picker lists each
 * configured agent's catalog provider, under a model company's own name or
 * the agent's described name.
 */
export default async function agentsDescribeStep(run, step, failures) {
  const described = await run.client.agents.describe()
  const names = described.agents.map((agent) => agent.name)
  if (new Set(names).size !== names.length)
    failures.push(`${step.kind}: agents.describe repeats an agent: ${names.join(", ")}`)
  const { agents } = await run.client.agents.list()
  const configured = agents.map((agent) => agent.agent)
  const missing = configured.filter((name) => !names.includes(name))
  if (missing.length)
    failures.push(
      `${step.kind}: agents.list configures undescribed agents: ${missing.join(", ")}`,
    )
  const order = names.filter((name) => configured.includes(name))
  if (order.join() !== configured.join())
    failures.push(
      `${step.kind}: agents.list order ${configured.join(", ")} is not descriptor order ${order.join(", ")}`,
    )
  const page = run.page
  const chip = dock(page).locator(css.modelChip)
  if (!(await waitFor(async () => !(await chip.isDisabled()), 10_000))) {
    failures.push(`${step.kind}: the established conversation's model chip is disabled`)
    return
  }
  await chip.click()
  const picker = page.locator(css.modelPicker)
  try {
    await picker.waitFor({ state: "visible", timeout: 10_000 })
    const displayNames = described.agents.map((agent) => agent.displayName)
    for (const agent of described.agents.filter((each) =>
      configured.includes(each.name),
    )) {
      const item = picker.locator(
        `${css.modelRail}[data-filter="${agent.catalogProvider}"]`,
      )
      if ((await item.count()) !== 1) {
        failures.push(
          `${step.kind}: the model picker lists no provider for ${agent.displayName}`,
        )
        continue
      }
      const label = (await item.innerText()).trim().replace(/ mock$/, "")
      if (
        label !== agent.displayName &&
        (label === agent.catalogProvider ||
          displayNames.some((name) => name !== agent.displayName && label.includes(name)))
      )
        failures.push(
          `${step.kind}: the model picker lists ${agent.displayName}'s models under ${JSON.stringify(label)}`,
        )
    }
  } finally {
    await page.keyboard.press("Escape")
    await picker.waitFor({ state: "hidden", timeout: 10_000 }).catch(() => {})
  }
}

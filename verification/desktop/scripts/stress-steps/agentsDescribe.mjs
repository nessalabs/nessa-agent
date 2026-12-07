import { css } from "../lib/selectors.mjs"
import { dock } from "../lib/stress-shared.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "agentsDescribes",
  default: 1,
  what: "agents.describe names every agent agents.list configures, each once and in descriptor order, and the window's model picker names each configured agent by the display name the description gives",
  after: 902,
}

/**
 * agentsDescribe: the gateway describes every agent its build knows, and the
 * window reads agent names from that answer alone, so the picker's agent
 * names are the described display names.
 */
export default async function agentsDescribeStep(run, step, failures) {
  const described = await run.client.agents.describe()
  const names = described.agents.map((agent) => agent.name)
  if (new Set(names).size !== names.length)
    failures.push(`${step}: agents.describe repeats an agent: ${names.join(", ")}`)
  const { agents } = await run.client.agents.list()
  const configured = agents.map((agent) => agent.agent)
  const missing = configured.filter((name) => !names.includes(name))
  if (missing.length)
    failures.push(
      `${step}: agents.list configures undescribed agents: ${missing.join(", ")}`,
    )
  const order = names.filter((name) => configured.includes(name))
  if (order.join() !== configured.join())
    failures.push(
      `${step}: agents.list order ${configured.join(", ")} is not descriptor order ${order.join(", ")}`,
    )
  const page = run.page
  const chip = dock(page).locator(css.modelChip)
  if (!(await waitFor(async () => !(await chip.isDisabled()), 10_000))) {
    failures.push(`${step}: the established conversation's model chip is disabled`)
    return
  }
  await chip.click()
  const picker = page.locator(css.modelPicker)
  try {
    await picker.waitFor({ state: "visible", timeout: 10_000 })
    const shown = await picker.evaluate((element) =>
      [
        element.textContent ?? "",
        ...[...element.querySelectorAll("[aria-label], [title]")].map(
          (named) =>
            `${named.getAttribute("aria-label") ?? ""} ${named.getAttribute("title") ?? ""}`,
        ),
      ].join(" "),
    )
    for (const agent of described.agents.filter((each) => configured.includes(each.name)))
      if (!shown.includes(agent.displayName))
        failures.push(`${step}: the model picker does not name ${agent.displayName}`)
  } finally {
    await page.keyboard.press("Escape")
    await picker.waitFor({ state: "hidden", timeout: 10_000 }).catch(() => {})
  }
}

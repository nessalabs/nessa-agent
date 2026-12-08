import { randomUUID } from "node:crypto"
import { join } from "node:path"
import { connectClient, waitFor } from "../lib/gateway-stack.mjs"
import { css } from "../lib/selectors.mjs"
import { INSTANCE, leaveTerminalSettings } from "../lib/stress-shared.mjs"
import { openTeams } from "./teams.mjs"

export const plan = {
  knob: "usageTabs",
  default: 1,
  what: "an admin's Settings › Teams › Usage & limits: the tab shows once the gateway has answered the window's limits read, the period is one button, the organization's cost limit is set from the tab's editor and the gateway lists it at that amount, the tab then shows its share, and Remove limit takes it off the gateway; a team's page sets that team's daily cost limit from its Cost limit section, the gateway lists it, and the section names it; where the gateway answers usage.summary the tab's total is the gateway's",
  after: 355,
}

const ORG_DOLLARS = 5000
const TEAM_DOLLARS = 5
const micros = (dollars) => dollars * 1_000_000
const money = new Intl.NumberFormat("en-US", {
  style: "currency",
  currency: "USD",
  minimumFractionDigits: 2,
})

const held = (limits, scope, period) =>
  limits.find(
    (each) =>
      each.period === period &&
      each.scope.kind === scope.kind &&
      (each.scope.id ?? "") === (scope.id ?? ""),
  )

async function putBack(admin, scope, period, was) {
  const { revision, limits } = await admin.budgets.list()
  const now = held(limits, scope, period)
  if (was && now?.limitMicros !== was.limitMicros)
    await admin.budgets.set(randomUUID(), revision, scope, period, was.limitMicros)
  if (!was && now) await admin.budgets.remove(randomUUID(), revision, scope, period)
}

export default async function usageTabStep(run, step, failures) {
  const page = run.page
  const admin = await connectClient(run.stack.gateway, INSTANCE)
  const teamName = `stress-usage-${step.index ?? 0}-s${run.knobs.seed}`
  const organization = { kind: "organization" }
  const shoot = (label) =>
    run.evidence
      ? page
          .screenshot({ path: join(run.evidence, `usage-${run.engine}-${label}.png`) })
          .catch(() => {})
      : Promise.resolve()
  const before = await admin.budgets.list()
  const orgWas = held(before.limits, organization, "month")
  const listed = await admin.groups.list()
  const root = listed.groups.find((each) => each.parentId == null)
  const made = await admin.groups.create(listed.revision, root.id, teamName)
  const team = { kind: "team", id: made.groupId }
  const editor = page.locator("[data-usage-editor]")
  const amount = editor.getByRole("textbox", { name: "Limit in dollars" })
  const listedLimit = (scope, period) => async () =>
    held((await admin.budgets.list()).limits, scope, period) ?? null
  try {
    await openTeams(page)
    await page
      .locator(css.settingsTab, { hasText: "Usage & limits" })
      .click({ timeout: 10_000 })
    const cap = page.locator("[data-usage-cap]")
    if (
      !(await cap.waitFor({ timeout: 15_000 }).then(
        () => true,
        () => false,
      ))
    ) {
      failures.push("Settings › Teams › Usage & limits does not open for an admin")
      return
    }
    const period = page.locator("[data-usage-window]")
    if ((await period.textContent())?.trim() !== "This month")
      failures.push(`the period button reads ${await period.textContent()}`)
    if (await page.getByText("Last month", { exact: true }).isVisible())
      failures.push("the other periods show before the period button is pressed")

    const at = new Date()
    const from = new Date(Date.UTC(at.getUTCFullYear(), at.getUTCMonth(), 1))
    const to = new Date(Date.UTC(at.getUTCFullYear(), at.getUTCMonth() + 1, 1))
    const day = (date) => date.toISOString().slice(0, 10)
    const total = page.locator("[data-usage-total]")
    const same = await waitFor(async () => {
      const answer = await admin.usage.summary({
        from: day(from),
        to: day(to),
        by: "organization",
      })
      const shown = (await total.textContent())?.trim()
      return shown === money.format(answer.total.costMicros / 1_000_000)
    }, 15_000)
    if (!same) failures.push("the tab's total is not the gateway's usage.summary total")

    await waitFor(async () => !(await cap.isDisabled()), 10_000)
    await cap.click()
    await amount.waitFor({ timeout: 10_000 })
    await amount.fill(String(ORG_DOLLARS))
    await editor.getByRole("button", { name: "Save" }).click()
    const set = await waitFor(listedLimit(organization, "month"), 10_000)
    if (set?.limitMicros !== micros(ORG_DOLLARS)) {
      failures.push(
        `the organization's limit on the gateway is ${set?.limitMicros}, not ${micros(ORG_DOLLARS)}`,
      )
      return
    }
    if (
      !(await waitFor(
        async () => /% of \$5,000$/.test(((await cap.textContent()) ?? "").trim()),
        10_000,
      ))
    )
      failures.push(`the tab reads ${await cap.textContent()} after the limit was set`)
    await shoot("limit-set")
    await cap.click()
    await editor.getByRole("button", { name: "Remove limit" }).click({ timeout: 10_000 })
    if (
      !(await waitFor(
        async () => (await listedLimit(organization, "month")()) === null,
        10_000,
      ))
    )
      failures.push("Remove limit left the organization's limit on the gateway")

    await page.locator(css.settingsTab, { hasText: "All teams" }).click()
    await page
      .locator(".settings-teams .teams-list")
      .getByText(teamName, { exact: true })
      .click({ timeout: 10_000 })
    const section = page.locator("[data-usage-cost-limit]")
    await section.getByRole("button", { name: "Set" }).click({ timeout: 10_000 })
    await amount.waitFor({ timeout: 10_000 })
    await amount.fill(String(TEAM_DOLLARS))
    await editor
      .locator('[data-slot="segmented-control-option"][data-value="day"]')
      .click()
    await editor.getByRole("button", { name: "Save" }).click()
    const teamSet = await waitFor(listedLimit(team, "day"), 10_000)
    if (teamSet?.limitMicros !== micros(TEAM_DOLLARS))
      failures.push(
        `the team's daily limit on the gateway is ${teamSet?.limitMicros}, not ${micros(TEAM_DOLLARS)}`,
      )
    if (
      !(await waitFor(
        async () => ((await section.textContent()) ?? "").includes("$5 a day"),
        10_000,
      ))
    )
      failures.push(`the team's page reads ${await section.textContent()}`)
    await shoot("team-limit")
  } finally {
    await page.keyboard.press("Escape").catch(() => {})
    await putBack(admin, team, "day", undefined).catch(() => {})
    await putBack(admin, organization, "month", orgWas).catch(() => {})
    const { revision } = await admin.groups.list()
    await admin.groups.delete(revision, made.groupId).catch(() => {})
    await leaveTerminalSettings(page).catch(() => {})
  }
}

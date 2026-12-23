import type { Locator } from "playwright"
import assert from "node:assert/strict"
import {
  advancedMode,
  gateway,
  LOOK_MS,
  mock,
  within,
  openSettingsTab,
  story,
  waitFor,
} from "../../src/index.ts"
import { METER, openUsage, usage } from "../usage-window.ts"

type Scope = { readonly kind: string; readonly id?: string }
type Limit = {
  readonly scope: Scope
  readonly period: string
  readonly limitMicros: number
}

const ORG_DOLLARS = 5000
const TEAM_DOLLARS = 5
const micros = (dollars: number) => dollars * 1_000_000
const money = new Intl.NumberFormat("en-US", {
  style: "currency",
  currency: "USD",
  minimumFractionDigits: 2,
})

const held = (limits: readonly Limit[], scope: Scope, period: string) =>
  limits.find(
    (each) =>
      each.period === period &&
      each.scope.kind === scope.kind &&
      (each.scope.id ?? "") === (scope.id ?? ""),
  )

export default story(
  {
    rule: "USAGE-003",
    scenario: "quiet-limit-cell",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, seed, abort }) => {
    const admin = await people.owner.client()
    const listed = await admin.calls.organization.listGroups()
    const root = listed.groups.find((group) => group.parentId === null)
    assert.ok(root, "the organization's groups have a root")
    const teamName = `Usage ${seed}`
    const made = await admin.calls.organization.createGroup({
      revision: listed.revision,
      parentId: root.id,
      name: teamName,
    })
    const organization: Scope = { kind: "organization" }
    const team: Scope = { kind: "team", id: made.groupId }
    const limitOf = (scope: Scope, period: string) => async () =>
      held((await admin.calls.account.listBudgets()).limits, scope, period)
    const shown = (locator: Locator) =>
      within(locator.textContent({ timeout: LOOK_MS }), null).then((text) =>
        (text ?? "").trim(),
      )

    const { page } = await people.owner.window("chromium")
    await advancedMode(page, abort)
    await openUsage(page, abort)
    const at = new Date(world.clock.wallNow())
    const from = new Date(Date.UTC(at.getUTCFullYear(), at.getUTCMonth(), 1))
      .toISOString()
      .slice(0, 10)
    const to = new Date(Date.UTC(at.getUTCFullYear(), at.getUTCMonth() + 1, 1))
      .toISOString()
      .slice(0, 10)
    const total = page.locator("[data-usage-total]")
    await waitFor(
      async () => {
        const answer = await admin.calls.account.getUsageSummary({
          from,
          to,
          by: "organization",
        })
        const displayed = (await total.count()) > 0 ? await shown(total) : ""
        return displayed === money.format(answer.total.costMicros / 1_000_000)
      },
      (matched) => matched,
      AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
      "the usage tab total to match usage.summary",
    )
    const cap = page.locator(usage.cap)
    const editor = page.locator(usage.editor)
    const amount = editor.getByRole("textbox", { name: "Limit in dollars" })
    await waitFor(
      () => within(cap.isDisabled({ timeout: LOOK_MS }), true),
      (disabled) => !disabled,
      abort,
      "the limit cell to take a click",
    )
    await cap.click()
    await amount.fill(String(ORG_DOLLARS))
    await editor.getByRole("button", { name: "Save" }).click()
    const set = await waitFor(
      limitOf(organization, "month"),
      (limit) => limit !== undefined,
      abort,
      "the gateway to list the organization's limit",
    )
    assert.ok(set)
    assert.equal(set.limitMicros, micros(ORG_DOLLARS))
    await waitFor(
      () => shown(cap),
      (text) => /% of \$5,000$/.test(text),
      abort,
      "the limit cell to show only its share of $5,000",
    )
    assert.equal(
      await cap.locator("*").count(),
      0,
      "the limit cell is its share in words, with no meter drawn inside it",
    )
    assert.match(((await cap.textContent()) ?? "").trim(), /^\d+% of \$5,000$/)
    assert.equal(
      await page.locator(`[data-usage] ${METER}`).count(),
      0,
      "the tab draws no meter",
    )
    await cap.click()
    await editor.getByRole("button", { name: "Remove limit" }).click({ timeout: 10_000 })
    await waitFor(
      limitOf(organization, "month"),
      (limit) => limit === undefined,
      abort,
      "Remove limit to take the organization's limit off the gateway",
    )

    await openSettingsTab(page, abort, "Teams", "All teams")
    await page
      .locator(usage.teamsList)
      .getByText(teamName, { exact: true })
      .click({ timeout: 10_000 })
    const section = page.locator(usage.teamLimit)
    await section.getByRole("button", { name: "Set" }).click({ timeout: 10_000 })
    await amount.fill(String(TEAM_DOLLARS))
    await editor
      .locator('[data-slot="segmented-control-option"][data-value="day"]')
      .click()
    await editor.getByRole("button", { name: "Save" }).click()
    const teamSet = await waitFor(
      limitOf(team, "day"),
      (limit) => limit !== undefined,
      abort,
      "the gateway to list the team's daily limit",
    )
    assert.ok(teamSet)
    assert.equal(teamSet.limitMicros, micros(TEAM_DOLLARS))
    await waitFor(
      () => shown(section),
      (text) => text.includes("$5 a day"),
      abort,
      "the team page to name the limit as $5 a day",
    )
    assert.match(
      (await section.textContent()) ?? "",
      /\d+%/,
      "the team page shows the limit's share",
    )
    assert.equal(await section.locator(METER).count(), 0, "the team page draws no meter")
  },
)

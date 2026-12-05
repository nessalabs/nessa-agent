import { randomUUID } from "node:crypto"
import { connectClient } from "../lib/gateway-stack.mjs"
import { refusal } from "../lib/stress-groups.mjs"
import { INSTANCE } from "../lib/stress-shared.mjs"

export const plan = {
  knob: "egressBudgets",
  default: 1,
  what: "an organization admin sets, lists and removes cost limits over the wire at the revision they read: a retry of one request answers its first result, a request id reused for another change is refused, a change from an older revision is refused revision_conflict, a limit on an unknown person is refused, the list shows the limit with its UTC day's end and its spend, the root group's usage, paged to the end, holds every row once, and the removed limit is gone",
  after: 353,
}

const DAY_MS = 86_400_000
const ids = (rows) => rows.map((row) => row.requestId)

async function everyRow(admin, filter) {
  const rows = []
  let cursor
  do {
    const page = await admin.budgets.usage({ ...filter, limit: 500, cursor })
    rows.push(...page.rows)
    cursor = page.cursor
  } while (cursor)
  return rows
}

export default async function egressBudgetStep(run, step, failures) {
  const admin = await connectClient(run.stack.gateway, INSTANCE)
  const tag = `stress-budget${step.index ?? 0}-${randomUUID()}`
  const scope = { kind: "person", id: (await admin.auth.session()).principalId }
  const mine = (limits) =>
    limits.find(
      (each) =>
        each.scope.kind === scope.kind &&
        each.scope.id === scope.id &&
        each.period === "day",
    )
  let placed = false
  try {
    const read = await admin.budgets.list()
    const revision = read.revision
    const set = await admin.budgets.set(`${tag}-set`, revision, scope, "day", 2_500_000)
    placed = true
    if (set.revision !== revision + 1)
      failures.push(`budget.set answered revision ${set.revision}, not ${revision + 1}`)
    const retried = await admin.budgets.set(
      `${tag}-set`,
      revision,
      scope,
      "day",
      2_500_000,
    )
    if (retried.revision !== set.revision)
      failures.push("a retried budget.set did not answer its first result")
    const reused = await refusal(
      admin.budgets.set(`${tag}-set`, set.revision, scope, "day", 1),
    )
    if (reused !== "invalid_request")
      failures.push(`a request id reused for another change answered ${reused}`)
    const stale = await refusal(
      admin.budgets.set(`${tag}-stale`, revision, scope, "month", 1),
    )
    if (stale !== "revision_conflict")
      failures.push(`a budget.set from an older revision answered ${stale}`)
    const nobody = await refusal(
      admin.budgets.set(
        `${tag}-nobody`,
        set.revision,
        { kind: "person", id: `${tag}-nobody` },
        "day",
        1,
      ),
    )
    if (nobody !== "budget_subject_not_found")
      failures.push(`a limit on an unknown person answered ${nobody}`)
    const before = Date.now()
    const listed = await admin.budgets.list()
    const after = Date.now()
    const limit = mine(listed.limits)
    if (!limit) failures.push("budget.list leaves out the limit just set")
    else {
      if (limit.limitMicros !== 2_500_000)
        failures.push(`the listed limit is ${limit.limitMicros}, not 2500000`)
      if (limit.revision !== set.revision)
        failures.push(
          `the listed limit carries revision ${limit.revision}, not ${set.revision}`,
        )
      const ends = [before - 60_000, before, after, after + 60_000].map(
        (at) => (Math.floor(at / DAY_MS) + 1) * DAY_MS,
      )
      if (!ends.includes(limit.periodEndMs))
        failures.push(
          `the listed limit's day ends at ${limit.periodEndMs}, not the UTC midnight after ${before}`,
        )
      if (!Number.isSafeInteger(limit.spentMicros) || limit.spentMicros < 0)
        failures.push(`the listed limit's spend is ${limit.spentMicros}`)
      if (!Number.isSafeInteger(limit.reservedMicros) || limit.reservedMicros < 0)
        failures.push(`the listed limit's reservation is ${limit.reservedMicros}`)
    }
    const { groups } = await admin.groups.list()
    const root = groups.find((group) => !group.parentId)
    if (!root) failures.push("group.list names no root group")
    else {
      const all = await everyRow(admin, {})
      const rooted = await everyRow(admin, { groupId: root.id })
      const known = new Set(ids(rooted))
      const missing = ids(all).filter((id) => !known.has(id))
      if (missing.length)
        failures.push(`the root group's usage leaves out ${missing.length} rows`)
      if (new Set(ids(all)).size !== all.length)
        failures.push("paging the usage ledger returned a row twice")
    }
    const unknown = await refusal(admin.budgets.usage({ groupId: `grp-${tag}` }))
    if (unknown !== "budget_subject_not_found")
      failures.push(`modelUsage.list for an unknown group answered ${unknown}`)
  } finally {
    if (placed) {
      const current = await admin.budgets.list().catch(() => undefined)
      if (current) {
        await admin.budgets
          .remove(`${tag}-drop`, current.revision, scope, "day")
          .catch((error) => failures.push(`budget.remove failed: ${error}`))
        const after = await admin.budgets.list().catch(() => undefined)
        if (after && mine(after.limits))
          failures.push("budget.list still shows the removed limit")
      }
    }
    admin.close()
  }
}

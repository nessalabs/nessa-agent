import { randomUUID } from "node:crypto"
import { connectClient } from "../lib/gateway-stack.mjs"
import { refusal } from "../lib/stress-groups.mjs"
import { INSTANCE } from "../lib/stress-shared.mjs"

export const plan = {
  knob: "egressBudgets",
  default: 1,
  what: "an organization admin sets, lists and removes cost limits over the wire at the revision they read: a retry of one request answers its first result, a request id reused for another change is refused, a change from an older revision is refused revision_conflict, a limit on an unknown person is refused, the list shows the limit with its UTC day's end and its spend, the root group's usage is every row, and the removed limit is gone",
  after: 353,
}

const DAY_MS = 86_400_000
const sameRows = (left, right) =>
  JSON.stringify(left.map((row) => row.requestId)) ===
  JSON.stringify(right.map((row) => row.requestId))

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
    const before = await admin.budgets.list()
    const revision = before.revision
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
    const listed = await admin.budgets.list()
    const limit = mine(listed.limits)
    if (!limit) failures.push("budget.list leaves out the limit just set")
    else {
      if (limit.limitMicros !== 2_500_000)
        failures.push(`the listed limit is ${limit.limitMicros}, not 2500000`)
      if (limit.revision !== set.revision)
        failures.push(
          `the listed limit carries revision ${limit.revision}, not ${set.revision}`,
        )
      const dayEnd = (Math.floor(Date.now() / DAY_MS) + 1) * DAY_MS
      if (limit.periodEndMs !== dayEnd && limit.periodEndMs !== dayEnd + DAY_MS)
        failures.push(
          `the listed limit's day ends at ${limit.periodEndMs}, not ${dayEnd}`,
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
      const all = await admin.budgets.usage({ limit: 500 })
      const rooted = await admin.budgets.usage({ groupId: root.id, limit: 500 })
      if (!all.cursor && !sameRows(all.rows, rooted.rows))
        failures.push("the root group's usage is not every row")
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

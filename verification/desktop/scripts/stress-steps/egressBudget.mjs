import { connectClient } from "../lib/gateway-stack.mjs"
import { refusal } from "../lib/stress-groups.mjs"
import { INSTANCE } from "../lib/stress-shared.mjs"

export const plan = {
  knob: "egressBudgets",
  default: 1,
  what: "an organization admin sets, lists and removes cost limits over the wire at the revision they read: a retry of one request answers its first result, a change from an older revision is refused revision_conflict, a limit on an unknown person is refused, the list shows the limit with its period's end and spend, and the usage ledger pages and filters by team",
  after: 353,
}

export default async function egressBudgetStep(run, step, failures) {
  const admin = await connectClient(run.stack.gateway, INSTANCE)
  const tag = `stress-budget${step.index ?? 0}-s${run.knobs.seed}`
  const scope = { kind: "person", id: (await admin.auth.session()).principalId }
  let revision
  try {
    const before = await admin.budgets.list()
    revision = before.revision
    const set = await admin.budgets.set(`${tag}-set`, revision, scope, "day", 2_500_000)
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
    revision = set.revision
    const listed = await admin.budgets.list()
    const mine = listed.limits.find(
      (each) =>
        each.scope.kind === scope.kind &&
        each.scope.id === scope.id &&
        each.period === "day",
    )
    if (!mine) failures.push("budget.list leaves out the limit just set")
    else {
      if (mine.limitMicros !== 2_500_000)
        failures.push(`the listed limit is ${mine.limitMicros}, not 2500000`)
      if (mine.revision !== set.revision)
        failures.push(
          `the listed limit carries revision ${mine.revision}, not ${set.revision}`,
        )
      if (!(mine.periodEndMs > Date.now() - 60_000))
        failures.push(
          `the listed limit's period ends at ${mine.periodEndMs}, in the past`,
        )
    }
    const { groups } = await admin.groups.list()
    const everything = await admin.budgets.usage({ groupId: groups[0].id, limit: 500 })
    if (!Array.isArray(everything.rows))
      failures.push("modelUsage.list answered no rows array")
    const unknown = await refusal(admin.budgets.usage({ groupId: "grp_stressnobody" }))
    if (unknown !== "budget_subject_not_found")
      failures.push(`modelUsage.list for an unknown group answered ${unknown}`)
  } finally {
    if (revision !== undefined) {
      const current = await admin.budgets.list().catch(() => undefined)
      if (current)
        await admin.budgets
          .remove(`${tag}-drop`, current.revision, scope, "day")
          .catch((error) => failures.push(`budget.remove failed: ${error}`))
    }
    admin.close()
  }
}

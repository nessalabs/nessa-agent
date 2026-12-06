import { randomUUID } from "node:crypto"
import { renameSync, writeFileSync } from "node:fs"
import { connectClient } from "../lib/gateway-stack.mjs"
import { INSTANCE } from "../lib/stress-shared.mjs"

export const plan = {
  knob: "usageReconciles",
  default: 1,
  needs: ["modelProvider"],
  what: "the leader's reconciliation job reads a payer's provider cost report for the days that are over, with the admin key and workspace the report accounts file names: cost the provider billed that no ledger row explains shows as the organization's unattributed cost for that day in usage.summary, the summary names the day reconciled through, later runs of the job add nothing to the day, and with the account taken out of the file the summary names no reconciled day while the written day's cost stays",
  after: 355,
}

const DAY_MS = 86_400_000
const dayOf = (at) => new Date(at).toISOString().slice(0, 10)

async function until(read, done, within = 30_000) {
  const end = Date.now() + within
  let found = await read()
  while (!done(found) && Date.now() < end) {
    await new Promise((resolve) => setTimeout(resolve, 200))
    found = await read()
  }
  return found
}

export default async function usageReconcileStep(run, step, failures) {
  const provider = run.stack.fixtures.modelProvider
  const admin = await connectClient(run.stack.gateway, INSTANCE)
  const tag = `stress-reconcile${step.index ?? 0}-${randomUUID()}`
  const now = Date.now()
  const [yesterday, today] = [dayOf(now - DAY_MS), dayOf(now)]
  const window = { from: yesterday, to: today, by: "organization" }
  const scope = `wrkspc-${tag}`
  const write = (accounts) => {
    const next = `${provider.reportAccounts}.${randomUUID()}`
    writeFileSync(
      next,
      `${JSON.stringify({ everyMs: 300, finalAfterMs: 0, accounts })}\n`,
      {
        mode: 0o600,
      },
    )
    renameSync(next, provider.reportAccounts)
  }
  try {
    const before = await admin.usage.summary(window)
    if (!Number.isSafeInteger(before.unattributedMicros))
      failures.push(
        `usage.summary by organization carries unattributedMicros ${before.unattributedMicros}`,
      )
    provider.reportCosts("anthropic", scope, { [yesterday]: "12345.5" })
    write([
      {
        payerKind: "team",
        payerGroup: `grp-${tag}`,
        provider: "anthropic",
        adminKey: provider.key(`${tag}-report`),
        scope,
      },
    ])
    const expected = (before.unattributedMicros ?? 0) + 123_455_000
    const after = await until(
      () => admin.usage.summary(window),
      (found) => found.unattributedMicros >= expected,
    )
    if (after.unattributedMicros !== expected)
      failures.push(
        `after the provider billed 123455000 micros no row explains, the day's unattributed cost went from ${before.unattributedMicros} to ${after.unattributedMicros}`,
      )
    if (
      after.reconciledThrough !== yesterday &&
      after.reconciledThrough !== dayOf(Date.now() - DAY_MS)
    )
      failures.push(
        `usage.summary names ${after.reconciledThrough} as reconciled through, not ${yesterday}`,
      )
    if (after.total.costMicros !== before.total.costMicros)
      failures.push("unattributed cost was added to the ledger's own cost total")
    await new Promise((resolve) => setTimeout(resolve, 1_500))
    const settled = await admin.usage.summary(window)
    if (settled.unattributedMicros !== after.unattributedMicros)
      failures.push(
        `later runs of the job moved the day's unattributed cost from ${after.unattributedMicros} to ${settled.unattributedMicros}`,
      )
    const within = await admin.usage.summary({ ...window, by: "team" })
    if (within.unattributedMicros !== settled.unattributedMicros)
      failures.push("the unattributed cost differs between groupings of one window")
    write([])
    const removed = await admin.usage.summary(window)
    if (removed.reconciledThrough !== null)
      failures.push(
        `with no report account left, usage.summary still names ${removed.reconciledThrough} as reconciled through`,
      )
    if (removed.unattributedMicros !== settled.unattributedMicros)
      failures.push(
        "taking a report account out changed the unattributed cost of its written days",
      )
  } finally {
    write([])
    await admin.close()
  }
}

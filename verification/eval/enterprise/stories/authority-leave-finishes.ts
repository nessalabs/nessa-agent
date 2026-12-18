import assert from "node:assert/strict"
import { enterprise, enterpriseOf, story, waitFor } from "../../src/index.ts"
import type { AuditRow, EnterpriseRow } from "../../src/enterprise.ts"

function checkLeaveFinishAudit(
  audit: readonly AuditRow[],
  leaveDueAtMs: number,
): { readonly holds: boolean; readonly why?: string } {
  const notDue = audit.filter(
    (entry) => entry.outcome === "refused" && entry.refusal === "leave_not_due",
  )
  if (notDue.length > 0)
    return {
      holds: false,
      why: `authority audited ${notDue.length} leave_not_due refusals`,
    }
  const finishes = audit.filter(
    (entry) => entry.outcome === "committed" && entry.change === "finishLeave",
  )
  if (finishes.length !== 1)
    return {
      holds: false,
      why: `expected 1 finishLeave commit in audit, found ${finishes.length}`,
    }
  const finishedAt = finishes[0]?.atMs
  if (typeof finishedAt !== "number" || finishedAt <= leaveDueAtMs)
    return {
      holds: false,
      why: `finishLeave committed at ${String(finishedAt)} before leaveDueAtMs ${leaveDueAtMs}`,
    }
  return { holds: true }
}

export default story(
  {
    rule: "ENTORG-020",
    scenario: "authority-leave-finishes",
    needs: ["world.local", "enterprise.authority"],
    world: { gateway: enterprise({ maxAgeMs: 500 }) },
  },
  async ({ world, abort }) => {
    const harness = enterpriseOf(world)
    try {
      const [a] = harness.orgs
      assert.ok(a !== undefined)

      const left = await harness.leave(a.organization)
      assert.equal(left.kind, "committed", `leave failed: ${JSON.stringify(left)}`)

      const rowsLeaving = await harness.rows()
      const servedLeaving = rowsLeaving.find(
        (row) => row.enterprise === harness.enterprise,
      )
      const orgRow = servedLeaving?.orgs.find(
        (org) => org.organization === a.organization,
      )
      assert.equal(orgRow?.state, "leaving")
      const leaveDueAtMs = orgRow?.leaveDueAtMs
      assert.equal(typeof leaveDueAtMs, "number")
      const due = leaveDueAtMs as number

      await new Promise((resolve) => setTimeout(resolve, 1_000))
      const stillLeaving = (await harness.rows())
        .find((row) => row.enterprise === harness.enterprise)
        ?.orgs.find((org) => org.organization === a.organization)
      assert.equal(stillLeaving?.state, "leaving")

      const finishedRow = await waitFor<EnterpriseRow | undefined>(
        async () => {
          const rows = await harness.rows()
          const served = rows.find((row) => row.enterprise === harness.enterprise)
          if (served === undefined) return undefined
          const row = served.orgs.find((org) => org.organization === a.organization)
          return row?.state === "left" ? served : undefined
        },
        (row): row is EnterpriseRow => row !== undefined,
        abort,
        "authority leave finisher to complete past due",
      )

      assert.ok(finishedRow !== undefined)
      assert.deepEqual(checkLeaveFinishAudit(finishedRow.audit, due), { holds: true })

      const plantedEarly = finishedRow.audit.map((entry) =>
        entry.outcome === "committed" && entry.change === "finishLeave"
          ? { ...entry, atMs: due }
          : entry,
      )
      assert.equal(checkLeaveFinishAudit(plantedEarly, due).holds, false)

      const plantedNotDue: readonly AuditRow[] = [
        ...finishedRow.audit,
        { outcome: "refused", refusal: "leave_not_due", atMs: due - 100 },
      ]
      assert.equal(checkLeaveFinishAudit(plantedNotDue, due).holds, false)
    } finally {
      await harness.calm()
    }
  },
)

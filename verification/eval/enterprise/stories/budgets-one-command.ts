import assert from "node:assert/strict"
import { gateway, story } from "../../src/index.ts"
import { refusalCode } from "../group-turns.ts"

export default story(
  {
    rule: "BUDGET-001",
    scenario: "request-id-names-one-command",
    needs: ["world.local"],
    world: { gateway: gateway.local() },
  },
  async ({ people }) => {
    const admin = await people.owner.client()
    const scope = {
      kind: "person" as const,
      id: (await admin.connection.get()).principalId,
    }
    const read = await admin.account.listBudgets()
    const set = await admin.account.setBudget(
      { ifRevision: read.revision, scope, period: "day", limitMicros: 2_500_000 },
      { requestId: "set" },
    )
    const retried = await admin.account.setBudget(
      { ifRevision: read.revision, scope, period: "day", limitMicros: 2_500_000 },
      { requestId: "set" },
    )
    assert.equal(retried.revision, set.revision, "a retry answers its first result")
    assert.equal(
      await refusalCode(
        admin.account.setBudget(
          { ifRevision: set.revision, scope, period: "day", limitMicros: 1 },
          { requestId: "set" },
        ),
      ),
      "request_reused",
      "a request id reused for another change is refused",
    )
    const nothing = await admin.account.deleteBudget(
      { ifRevision: set.revision, scope, period: "month" },
      { requestId: "none" },
    )
    assert.equal(nothing.revision, set.revision, "removing no limit moves no revision")
    assert.equal((await admin.account.listBudgets()).revision, set.revision)
  },
)

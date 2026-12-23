import assert from "node:assert/strict"
import { gateway, nessaClient, story } from "../../src/index.ts"
import { refused } from "../refusal.ts"

export default story(
  {
    rule: "BUDGET-001",
    scenario: "request-id-names-one-command",
    needs: ["world.local"],
    world: { gateway: gateway.local() },
  },
  async ({ people }) => {
    const { budgetRefusal } = await nessaClient()
    const admin = await people.owner.client()
    const scope = {
      kind: "person" as const,
      id: (await admin.calls.connection.get()).principalId,
    }
    const read = await admin.calls.account.listBudgets()
    const set = await admin.calls.account.setBudget(
      { revision: read.revision, scope, period: "day", limitMicros: 2_500_000 },
      { requestId: "set" },
    )
    const retried = await admin.calls.account.setBudget(
      { revision: read.revision, scope, period: "day", limitMicros: 2_500_000 },
      { requestId: "set" },
    )
    assert.equal(retried.revision, set.revision, "a retry answers its first result")
    assert.equal(
      await refused(
        admin.calls.account.setBudget(
          { revision: set.revision, scope, period: "day", limitMicros: 1 },
          { requestId: "set" },
        ),
        budgetRefusal,
      ),
      "invalid_request",
      "a request id reused for another change is refused",
    )
    const nothing = await admin.calls.account.deleteBudget(
      { revision: set.revision, scope, period: "month" },
      { requestId: "none" },
    )
    assert.equal(nothing.revision, set.revision, "removing no limit moves no revision")
    assert.equal((await admin.calls.account.listBudgets()).revision, set.revision)
  },
)

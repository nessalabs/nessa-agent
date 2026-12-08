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
      id: (await admin.auth.session()).principalId,
    }
    const read = await admin.budgets.list()
    const set = await admin.budgets.set("set", read.revision, scope, "day", 2_500_000)
    const retried = await admin.budgets.set("set", read.revision, scope, "day", 2_500_000)
    assert.equal(retried.revision, set.revision, "a retry answers its first result")
    assert.equal(
      await refused(
        admin.budgets.set("set", set.revision, scope, "day", 1),
        budgetRefusal,
      ),
      "invalid_request",
      "a request id reused for another change is refused",
    )
    const nothing = await admin.budgets.remove("none", set.revision, scope, "month")
    assert.equal(nothing.revision, set.revision, "removing no limit moves no revision")
    assert.equal((await admin.budgets.list()).revision, set.revision)
  },
)

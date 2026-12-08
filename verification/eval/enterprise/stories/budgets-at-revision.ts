import assert from "node:assert/strict"
import { gateway, nessaClient, story } from "../../src/index.ts"
import { refused } from "../refusal.ts"

const DAY_MS = 86_400_000

export default story(
  {
    rule: "BUDGET-001",
    scenario: "set-list-remove-at-the-revision-read",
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
    assert.equal(set.revision, read.revision + 1)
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
    assert.equal(
      await refused(
        admin.budgets.set("stale", read.revision, scope, "month", 1),
        budgetRefusal,
      ),
      "revision_conflict",
    )
    const listed = await admin.budgets.list()
    const mine = listed.limits.filter(
      (limit) =>
        limit.scope.kind === scope.kind &&
        limit.scope.id === scope.id &&
        limit.period === "day",
    )
    assert.equal(mine.length, 1, "the limit set is listed once")
    const [limit] = mine
    assert.equal(limit.limitMicros, 2_500_000)
    assert.equal(limit.revision, set.revision)
    assert.equal(limit.periodEndMs % DAY_MS, 0, "the day ends at a UTC midnight")
    assert.ok(limit.setAtMs !== undefined, "the limit says when it was set")
    const dayEnd = Math.ceil((limit.setAtMs + 1) / DAY_MS) * DAY_MS
    assert.ok(
      [dayEnd, dayEnd + DAY_MS].includes(limit.periodEndMs),
      "the day is the one the limit was set in, or the next if midnight passed since",
    )
    assert.equal(limit.spentMicros, 0)
    assert.equal(limit.reservedMicros, 0)
    const removed = await admin.budgets.remove("drop", listed.revision, scope, "day")
    assert.equal(removed.revision, listed.revision + 1)
    const gone = await admin.budgets.list()
    assert.equal(gone.revision, removed.revision)
    assert.ok(
      !gone.limits.some((each) => each.scope.id === scope.id && each.period === "day"),
      "the removed limit is not listed",
    )
  },
)

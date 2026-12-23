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
      id: (await admin.calls.connection.get()).principalId,
    }
    const read = await admin.calls.account.listBudgets()
    const set = await admin.calls.account.setBudget(
      { revision: read.revision, scope, period: "day", limitMicros: 2_500_000 },
      { requestId: "set" },
    )
    assert.equal(set.revision, read.revision + 1)
    assert.equal(
      await refused(
        admin.calls.account.setBudget(
          { revision: read.revision, scope, period: "month", limitMicros: 1 },
          { requestId: "stale" },
        ),
        budgetRefusal,
      ),
      "revision_conflict",
      "a change from a revision already passed is refused",
    )
    const listed = await admin.calls.account.listBudgets()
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
    const removed = await admin.calls.account.deleteBudget(
      { revision: listed.revision, scope, period: "day" },
      { requestId: "drop" },
    )
    assert.equal(removed.revision, listed.revision + 1)
    const gone = await admin.calls.account.listBudgets()
    assert.equal(gone.revision, removed.revision)
    assert.ok(
      !gone.limits.some((each) => each.scope.id === scope.id && each.period === "day"),
      "the removed limit is not listed",
    )
  },
)

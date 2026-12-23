import assert from "node:assert/strict"
import { gateway, nessaClient, story } from "../../src/index.ts"
import { refused } from "../refusal.ts"

export default story(
  {
    rule: "BUDGET-002",
    scenario: "live-team-or-active-person",
    needs: ["world.local"],
    world: { gateway: gateway.local() },
  },
  async ({ people }) => {
    const { budgetRefusal } = await nessaClient()
    const admin = await people.owner.client()
    const { revision } = await admin.calls.account.listBudgets()
    const groups = await admin.calls.organization.listGroups()
    const root = groups.groups.find((group) => group.parentId === null)
    assert.ok(root, "the organization's groups have a root")
    const team = await admin.calls.organization.createGroup({
      revision: groups.revision,
      parentId: root.id,
      name: "team",
    })
    const cases = [
      { kind: "person" as const, id: "nobody" },
      { kind: "team" as const, id: "grp-nobody" },
      { kind: "team" as const, id: root.id },
    ]
    for (const scope of cases)
      assert.equal(
        await refused(
          admin.calls.account.setBudget(
            { revision, scope, period: "day", limitMicros: 1 },
            { requestId: `set-${scope.id}` },
          ),
          budgetRefusal,
        ),
        "budget_subject_not_found",
        `a limit on ${scope.kind} ${scope.id}`,
      )
    assert.equal(
      await refused(
        admin.calls.account.listUsageModelRequests({ groupId: "grp-nobody" }),
        budgetRefusal,
      ),
      "budget_subject_not_found",
    )
    const kept = await admin.calls.account.listBudgets()
    assert.equal(kept.revision, revision, "a refused limit changes nothing")
    const teamLimit = await admin.calls.account.setBudget(
      {
        revision,
        scope: { kind: "team", id: team.groupId },
        period: "month",
        limitMicros: 1_000_000,
      },
      { requestId: "team" },
    )
    assert.equal(teamLimit.revision, revision + 1, "a live team takes a limit")
  },
)

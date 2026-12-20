import assert from "node:assert/strict"
import {
  enterprise,
  enterpriseOf,
  person,
  story,
  type AuthorityAnswer,
} from "../../src/index.ts"

function viewMark(answer: AuthorityAnswer): {
  readonly revision: number
  readonly issuedAtMs: number
} {
  assert.equal(answer.kind, "view", `expected a view, got ${JSON.stringify(answer)}`)
  const revision = answer.kind === "view" ? answer.view.revision : undefined
  const issuedAtMs = answer.kind === "view" ? answer.view.issuedAtMs : undefined
  assert.equal(typeof revision, "number")
  assert.equal(typeof issuedAtMs, "number")
  return { revision: revision as number, issuedAtMs: issuedAtMs as number }
}

export default story(
  {
    rule: "ENTORG-010",
    scenario: "authority-down",
    needs: ["world.local", "enterprise.authority", "clock.warp.wall"],
    world: {
      gateway: enterprise({ secondOrg: true }),
      people: { owner: person({ role: "owner" }), ada: person() },
    },
  },
  async ({ world, people }) => {
    const harness = enterpriseOf(world)
    try {
      const [a] = harness.orgs
      assert.ok(a !== undefined, "fixture joins at least one organization")

      const owner = await people.owner.client()
      const ada = await people.ada.client()

      const firstMark = viewMark(await harness.view(a.organization))
      assert.equal((await harness.view(a.organization, firstMark)).kind, "notModified")

      await harness.authorityDown()
      await harness.issueStaleViews()

      assert.ok(
        world.clock.wallNow() - firstMark.issuedAtMs > harness.maxAgeMs,
        "held view aged past maxAgeMs while authority is paused",
      )

      const ownChoices = await ada.channels.ownerChoices()
      assert.ok(
        ownChoices.owners.length > 0,
        "own members keep working while the authority is unreachable",
      )
      const ownerChoices = await owner.channels.ownerChoices()
      assert.ok(ownerChoices.owners.length > 0)

      const downView = await harness.view(a.organization)
      assert.equal(downView.kind, "unreachable")
      const downPublish = await harness.publish(a.organization, 1)
      assert.equal(downPublish.kind, "unreachable")

      await harness.authorityUp()
      await harness.issueFreshViews()

      const recoveredMark = viewMark(await harness.view(a.organization, firstMark))
      assert.ok(
        recoveredMark.issuedAtMs > firstMark.issuedAtMs,
        `recovered view issuedAtMs (${recoveredMark.issuedAtMs}) must advance past stale mark (${firstMark.issuedAtMs})`,
      )
    } finally {
      await harness.calm()
    }
  },
)

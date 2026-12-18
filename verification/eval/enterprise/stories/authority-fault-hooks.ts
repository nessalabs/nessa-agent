import assert from "node:assert/strict"
import {
  enterprise,
  enterpriseOf,
  NotReachedError,
  story,
  type AuthorityAnswer,
} from "../../src/index.ts"

function issuedAt(answer: AuthorityAnswer): number {
  assert.equal(answer.kind, "view", `expected a view, got ${JSON.stringify(answer)}`)
  const issued = answer.kind === "view" ? answer.view.issuedAtMs : undefined
  assert.equal(typeof issued, "number")
  return issued as number
}

export default story(
  {
    rule: "ENTCHAOS-002",
    scenario: "authority-fault-hooks",
    needs: ["world.local", "enterprise.authority"],
    world: { gateway: enterprise({ secondOrg: true }) },
  },
  async ({ world }) => {
    const harness = enterpriseOf(world)
    try {
      const [a, b] = harness.orgs
      assert.ok(a !== undefined && b !== undefined, "the fixture joins two organizations")
      const served = (await harness.rows()).find(
        (row) => row.enterprise === harness.enterprise,
      )
      assert.deepEqual(
        served?.orgs.map((org) => [org.organization, org.state]),
        [
          [a.organization, "joined"],
          [b.organization, "joined"],
        ],
      )
      const retired = (await harness.rows()).filter((row) =>
        harness.orgs.some((org) => org.ofOne === row.enterprise),
      )
      assert.ok(retired.every((row) => row.revision === null))

      const second = await harness.secondOrg?.owner()
      assert.ok(
        second !== undefined,
        "the second organization's gateway answers its owner",
      )
      second.close()

      const before = await harness.revision()
      const race = await harness.race(a.organization, 3, () => ({
        kind: "invite",
        organizationName: "Race",
        expiresAtMs: 4_102_444_800_000,
      }))
      assert.equal(
        race.filter((answer) => answer.kind === "committed" || answer.kind === "invited")
          .length,
        1,
      )
      assert.deepEqual(
        race
          .filter((answer) => answer.kind !== "committed" && answer.kind !== "invited")
          .map((answer) => (answer.kind === "error" ? answer.code : answer.kind)),
        ["conflict", "conflict"],
      )
      assert.equal(await harness.revision(), before + 1)

      await harness.storeUnavailable(true)
      const held = await harness.publish(a.organization, 1)
      assert.deepEqual(held.kind === "error" ? held.code : held.kind, "unavailable")
      await harness.storeUnavailable(false)
      assert.equal(await harness.revision(), before + 1)
      assert.equal((await harness.publish(a.organization, 1)).kind, "committed")

      const fresh = issuedAt(await harness.view(a.organization))
      await harness.issueStaleViews()
      const old = issuedAt(await harness.view(a.organization))
      assert.ok(
        fresh - old > harness.maxAgeMs,
        `a view held past its maximum age was issued ${fresh - old} ms earlier`,
      )
      await harness.issueFreshViews()

      await harness.authorityDown()
      const silent = await harness.publish(b.organization, 1)
      assert.equal(silent.kind, "unreachable")
      await harness.authorityUp()
      const late = await harness.publish(b.organization, 1)
      assert.ok(
        late.kind === "committed" || late.kind === "unchanged",
        `the paused publish is decided once the authority runs: ${JSON.stringify(late)}`,
      )

      await assert.rejects(harness.rotateSigner(), NotReachedError)
    } finally {
      await harness.calm()
    }
  },
)

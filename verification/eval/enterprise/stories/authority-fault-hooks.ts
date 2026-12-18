import assert from "node:assert/strict"
import { enterprise, enterpriseOf, story, type AuthorityAnswer } from "../../src/index.ts"
import type { AuthorityAuditRow } from "../../src/enterprise.ts"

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

function checkRotationAudit(
  entries: readonly AuthorityAuditRow[],
  from: string,
  to: string,
): { readonly holds: boolean; readonly why?: string } {
  const rotated = entries.find(
    (entry) =>
      entry.event.kind === "keyRotated" &&
      entry.event.from === from &&
      entry.event.to === to,
  )
  if (rotated === undefined)
    return { holds: false, why: "no matching keyRotated entry in authority audit" }
  if (typeof rotated.initiator !== "string" || rotated.initiator.length === 0)
    return { holds: false, why: "keyRotated entry has no initiator" }
  return { holds: true }
}

export default story(
  {
    rule: "ENTCHAOS-002",
    scenario: "authority-fault-hooks",
    needs: ["world.local", "enterprise.authority", "fault.flags"],
    world: { gateway: enterprise({ secondOrg: true, maxAgeMs: 600 }) },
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

      const firstMark = viewMark(await harness.view(a.organization))
      assert.equal((await harness.view(a.organization, firstMark)).kind, "notModified")
      const halfWait = Math.floor(harness.maxAgeMs / 2) + 100
      await new Promise((resolve) => setTimeout(resolve, halfWait))
      const refreshed = viewMark(await harness.view(a.organization, firstMark))
      assert.ok(
        refreshed.issuedAtMs - firstMark.issuedAtMs >= Math.floor(harness.maxAgeMs / 2),
        `refreshed view issuedAtMs did not advance past half max age (${refreshed.issuedAtMs} vs ${firstMark.issuedAtMs})`,
      )

      const ownChannel = await harness.replay(
        a.organization,
        a.organization,
        "enterprise.view",
        { organization: a.organization },
      )
      assert.equal(
        ownChannel.kind,
        "view",
        `positive replay control on own channel failed: ${JSON.stringify(ownChannel)}`,
      )
      const revBeforeReplay = await harness.revision()
      const replayed = await harness.replay(
        a.organization,
        b.organization,
        "enterprise.view",
        { organization: a.organization },
      )
      assert.deepEqual(
        replayed.kind === "error" ? replayed.code : replayed.kind,
        "unauthenticated",
      )
      assert.equal(await harness.revision(), revBeforeReplay)

      await harness.authorityDown()
      const silent = await harness.publish(b.organization, 1)
      assert.equal(silent.kind, "unreachable")
      await harness.authorityUp()
      const late = await harness.publish(b.organization, 1)
      assert.ok(
        late.kind === "committed" || late.kind === "unchanged",
        `the paused publish is decided once the authority runs: ${JSON.stringify(late)}`,
      )

      const rotated = await harness.rotateSigner()
      assert.equal(rotated.status, "rotated")
      assert.match(rotated.initiator, /^operator:.+/)
      assert.ok(
        typeof rotated.from === "string" &&
          typeof rotated.to === "string" &&
          rotated.from !== rotated.to,
      )
      const audit = await harness.authorityAudit()
      assert.deepEqual(checkRotationAudit(audit, rotated.from, rotated.to), {
        holds: true,
      })
      const plantedNoInitiator: readonly AuthorityAuditRow[] = audit.map((entry) =>
        entry.event.kind === "keyRotated" ? { ...entry, initiator: null } : entry,
      )
      assert.equal(
        checkRotationAudit(plantedNoInitiator, rotated.from, rotated.to).holds,
        false,
      )
    } finally {
      await harness.calm()
    }
  },
)

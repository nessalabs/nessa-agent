import assert from "node:assert/strict"
import {
  enterprise,
  enterpriseOf,
  nessaClient,
  story,
  waitFor,
  waitForDirectorySync,
} from "../../src/index.ts"
import { realTimer } from "../../src/time.ts"
import { signInHostedSession, type HostedSession } from "../hosted-window.ts"

export default story(
  {
    rule: "ENTORG-008",
    scenario: "join-two-orgs",
    needs: ["world.local", "enterprise.authority"],
    world: { gateway: enterprise({ linked: true, joined: false, secondOrg: true }) },
  },
  async ({ world, abort }) => {
    const harness = enterpriseOf(world)
    let sessionA: HostedSession | undefined
    let sessionB: HostedSession | undefined
    try {
      assert.ok(world.gateway, "world has a primary organization gateway")
      assert.ok(harness.secondOrg, "enterprise world includes a second organization")
      await waitForDirectorySync(harness.idp, realTimer())

      const wallNow = () => world.clock.wallNow()
      sessionA = await signInHostedSession(
        world.gateway.url,
        "admin_a",
        wallNow,
        "eval-ent-join-a",
      )
      sessionB = await signInHostedSession(
        harness.secondOrg.url,
        "admin_b",
        wallNow,
        "eval-ent-join-b",
      )
      const ownerA = sessionA.client
      const ownerB = sessionB.client

      const beforeA = await ownerA.calls.organization.getEnterprise()
      const beforeB = await ownerB.calls.organization.getEnterprise()
      assert.equal(beforeA.ofOne, true, "org A starts as an enterprise of one")
      assert.equal(beforeB.ofOne, true, "org B starts as an enterprise of one")

      const keysA = await ownerA.calls.organization.listKeys()
      const keysB = await ownerB.calls.organization.listKeys()
      const keyA = keysA.keys[0]
      const keyB = keysB.keys[0]
      assert.ok(keyA, "org A exposes a signing key")
      assert.ok(keyB, "org B exposes a signing key")

      const inviteA = await harness.invite(keysA.organizationName, {
        organization: keysA.organizationId,
        key: keyA,
        ofOne: beforeA.enterpriseId,
      })
      const inviteB = await harness.invite(keysB.organizationName, {
        organization: keysB.organizationId,
        key: keyB,
        ofOne: beforeB.enterpriseId,
      })

      const inspectedA = await ownerA.calls.organization.getEnterpriseInvite({
        token: inviteA.token,
      })
      assert.equal(inspectedA.enterprise, harness.enterprise)
      assert.ok(inspectedA.fingerprint.length > 0, "invite exposes a TOFU fingerprint")

      const joinedA = await ownerA.calls.organization.joinEnterprise({
        token: inviteA.token,
      })
      assert.equal(joinedA.state, "joined")
      assert.equal(joinedA.enterprise, harness.enterprise)

      const joinedB = await ownerB.calls.organization.joinEnterprise({
        token: inviteB.token,
      })
      assert.equal(joinedB.state, "joined")
      assert.equal(joinedB.enterprise, harness.enterprise)

      const afterA = await waitFor(
        () => ownerA.calls.organization.getEnterprise(),
        (status) =>
          status.ofOne === false &&
          status.enterpriseId === harness.enterprise &&
          status.organizations.filter((org) => org.state === "joined").length >= 2,
        abort,
        "org A sees both joined organizations in its served enterprise view",
      )
      const afterB = await waitFor(
        () => ownerB.calls.organization.getEnterprise(),
        (status) =>
          status.ofOne === false &&
          status.enterpriseId === harness.enterprise &&
          status.organizations.filter((org) => org.state === "joined").length >= 2,
        abort,
        "org B sees both joined organizations in its served enterprise view",
      )

      const orgIdsA = afterA.organizations.map((org) => org.organizationId).sort()
      const orgIdsB = afterB.organizations.map((org) => org.organizationId).sort()
      assert.deepEqual(
        orgIdsA,
        orgIdsB,
        "both gateways see the same joined organizations in their views",
      )

      sessionA.client.close()
      sessionA = undefined
      await world.server.restart()
      sessionA = await signInHostedSession(
        world.gateway.url,
        "admin_a",
        wallNow,
        "eval-ent-join-a-restarted",
      )
      const ownerARestarted = sessionA.client
      const afterRestartA = await waitFor(
        () => ownerARestarted.calls.organization.getEnterprise(),
        (status) =>
          status.ofOne === false &&
          status.enterpriseId === harness.enterprise &&
          status.organizations.filter((org) => org.state === "joined").length >= 2,
        abort,
        "org A reconnects to the served enterprise after gateway restart",
      )
      assert.deepEqual(
        afterRestartA.organizations.map((org) => org.organizationId).sort(),
        orgIdsB,
        "restarted gateway A still sees both joined organizations",
      )

      const { Refusal } = await nessaClient()
      const duplicateInvite = await harness.invite(keysA.organizationName)
      await assert.rejects(
        ownerARestarted.calls.organization.joinEnterprise({
          token: duplicateInvite.token,
        }),
        (error: unknown) => error instanceof Refusal,
        "re-joining while already in an enterprise is refused",
      )

      const leftA = await ownerARestarted.calls.organization.leaveEnterprise()
      assert.equal(leftA.state, "leaving")
    } finally {
      sessionA?.client.close()
      sessionB?.client.close()
      await harness.calm()
    }
  },
)

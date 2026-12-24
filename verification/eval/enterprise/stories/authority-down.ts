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
    rule: "ENTORG-010",
    scenario: "authority-down",
    needs: ["world.local", "enterprise.authority"],
    world: {
      gateway: enterprise({
        linked: true,
        joined: false,
        secondOrg: true,
        maxAgeMs: 5_000,
      }),
    },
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
        "eval-auth-down-a",
      )
      sessionB = await signInHostedSession(
        harness.secondOrg.url,
        "admin_b",
        wallNow,
        "eval-auth-down-b",
      )
      const ownerA = sessionA.client
      const ownerB = sessionB.client

      const beforeA = await ownerA.calls.organization.getEnterprise()
      const beforeB = await ownerB.calls.organization.getEnterprise()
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
      const joinedA = await ownerA.calls.organization.joinEnterprise({
        token: inviteA.token,
      })
      assert.equal(joinedA.state, "joined")
      const joinedB = await ownerB.calls.organization.joinEnterprise({
        token: inviteB.token,
      })
      assert.equal(joinedB.state, "joined")

      const statusA = await waitFor(
        () => ownerA.calls.organization.getEnterprise(),
        (status) =>
          status.ofOne === false &&
          status.view.fresh &&
          status.organizations.filter((org) => org.state === "joined").length >= 2,
        abort,
        "org A holds a fresh view with both joined organizations",
      )
      const orgB = statusA.organizations.find((org) => !org.yours)
      assert.ok(orgB, "org A sees sibling organization B")

      const freshSearch = await waitFor(
        () => ownerA.calls.organization.searchEnterprisePeople({ query: "" }),
        (page) => page.people.length > 0,
        abort,
        "directory search lists joined people while the enterprise view is fresh",
      )
      assert.ok(freshSearch.people.length > 0)

      await harness.authorityDown()

      const staleStatus = await waitFor(
        () => ownerA.calls.organization.getEnterprise(),
        (status) => status.view.fresh === false,
        abort,
        "held enterprise view ages past maxAgeMs while authority is paused",
      )
      assert.ok(staleStatus.view.ageMs > staleStatus.view.maxAgeMs)

      const ownChoices = await ownerA.calls.organization.listOwners()
      assert.ok(
        ownChoices.owners.length > 0,
        "own members keep working while the authority is unreachable",
      )

      const { DirectoryErrorCode, Refusal } = await nessaClient()
      const isDirectoryViewTooOld = (error: unknown): boolean =>
        error instanceof Refusal && error.code === DirectoryErrorCode.DirectoryViewTooOld

      await assert.rejects(
        ownerA.calls.organization.searchEnterprisePeople({ query: "" }),
        isDirectoryViewTooOld,
        "cross-organization people search is refused with directory_view_too_old",
      )
      await assert.rejects(
        ownerA.calls.organization.listEnterpriseTeams({
          organization: orgB.organizationId,
        }),
        isDirectoryViewTooOld,
        "cross-organization team listing is refused with directory_view_too_old",
      )

      await harness.authorityUp()
      await harness.issueFreshViews()

      await waitFor(
        () => ownerA.calls.organization.getEnterprise(),
        (status) => status.view.fresh === true,
        abort,
        "org A recovers a fresh signed view once the authority returns",
      )

      const recovered = await ownerA.calls.organization.searchEnterprisePeople({
        query: "",
      })
      assert.ok(
        recovered.people.length > 0,
        "cross-organization directory search recovers on the next signed view",
      )
    } finally {
      sessionA?.client.close()
      sessionB?.client.close()
      await harness.calm()
    }
  },
)

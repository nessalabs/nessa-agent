import assert from "node:assert/strict"
import { DirectoryErrorCode, NessaRpcError } from "@nessa/client"
import { enterprise, enterpriseOf, person, story, waitFor } from "../../src/index.ts"

function isDirectoryViewTooOld(error: unknown): boolean {
  return (
    error instanceof NessaRpcError &&
    error.code === DirectoryErrorCode.DirectoryViewTooOld
  )
}

export default story(
  {
    rule: "ENTORG-010",
    scenario: "authority-down",
    needs: ["world.local", "enterprise.authority", "enterprise.link", "clock.warp.wall"],
    world: {
      gateway: enterprise({ joined: false, secondOrg: true }),
      people: { owner: person({ role: "owner" }), ada: person() },
    },
  },
  async ({ world, people, abort }) => {
    const harness = enterpriseOf(world)
    try {
      assert.ok(harness.secondOrg, "enterprise world includes a second organization")
      const ownerA = await people.owner.client()
      const ada = await people.ada.client()
      const ownerB = await harness.secondOrg.owner()
      try {
        const beforeA = await ownerA.enterprise.status()
        const beforeB = await ownerB.enterprise.status()
        const keysA = await ownerA.org.keys()
        const keysB = await ownerB.org.keys()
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
        await ownerA.enterprise.join({ token: inviteA.token })
        await ownerB.enterprise.join({ token: inviteB.token })

        const statusA = await waitFor(
          () => ownerA.enterprise.status(),
          (status) =>
            status.ofOne === false &&
            status.view.fresh &&
            status.organizations.filter((org) => org.state === "joined").length >= 2,
          abort,
          "org A holds a fresh view with both joined organizations",
        )
        const orgB = statusA.organizations.find((org) => !org.yours)
        assert.ok(orgB, "org A sees sibling organization B")

        const freshSearch = await ownerA.enterprise.searchPeople({ query: "" })
        assert.ok(
          freshSearch.people.length > 0,
          "directory search works while the enterprise view is fresh",
        )

        await harness.authorityDown()
        await harness.issueStaleViews()

        const staleStatus = await waitFor(
          () => ownerA.enterprise.status(),
          (status) => status.view.fresh === false,
          abort,
          "held enterprise view ages past maxAgeMs while authority is paused",
        )
        assert.ok(staleStatus.view.ageMs > staleStatus.view.maxAgeMs)

        const ownChoices = await ada.channels.ownerChoices()
        assert.ok(
          ownChoices.owners.length > 0,
          "own members keep working while the authority is unreachable",
        )

        await assert.rejects(
          ownerA.enterprise.searchPeople({ query: "" }),
          isDirectoryViewTooOld,
          "cross-organization people search is refused with directory_view_too_old",
        )
        await assert.rejects(
          ownerA.enterprise.teams({ organization: orgB.organizationId }),
          isDirectoryViewTooOld,
          "cross-organization team listing is refused with directory_view_too_old",
        )

        await harness.authorityUp()
        await harness.issueFreshViews()

        await waitFor(
          () => ownerA.enterprise.status(),
          (status) => status.view.fresh === true,
          abort,
          "org A recovers a fresh signed view once the authority returns",
        )

        const recovered = await ownerA.enterprise.searchPeople({ query: "" })
        assert.ok(
          recovered.people.length > 0,
          "cross-organization directory search recovers on the next signed view",
        )
      } finally {
        ownerB.close()
      }
    } finally {
      await harness.calm()
    }
  },
)

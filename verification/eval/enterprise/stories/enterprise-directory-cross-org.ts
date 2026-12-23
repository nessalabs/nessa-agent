import assert from "node:assert/strict"
import { enterprise, enterpriseOf, person, story, waitFor } from "../../src/index.ts"

export default story(
  {
    rule: "ENTDIR-005",
    scenario: "hide-removes-from-search",
    needs: ["world.local", "enterprise.authority", "enterprise.link"],
    world: {
      gateway: enterprise({ joined: true, secondOrg: true }),
      people: { owner: person({ role: "owner" }) },
    },
  },
  async ({ world, people, abort }) => {
    const harness = enterpriseOf(world)
    try {
      assert.ok(harness.secondOrg, "enterprise world includes a second organization")
      const ownerA = await people.owner.client()
      const ownerB = await harness.secondOrg.owner()

      const statusA = await waitFor(
        () => ownerA.calls.organization.getEnterprise(),
        (status) =>
          status.organizations.filter((org) => org.state === "joined").length >= 2,
        abort,
        "org A sees both joined organizations",
      )
      const orgA = statusA.organizations.find((org) => org.yours)
      assert.ok(orgA, "org A identifies itself")

      const statusB = await waitFor(
        () => ownerB.calls.organization.getEnterprise(),
        (status) =>
          status.organizations.filter((org) => org.state === "joined").length >= 2,
        abort,
        "org B sees both joined organizations",
      )
      const orgB = statusB.organizations.find((org) => org.yours)
      assert.ok(orgB, "org B identifies itself")

      const groupsBefore = await ownerB.calls.organization.listGroups()
      const root = groupsBefore.groups.find((group) => group.parentId === null)
      assert.ok(root, "org B groups have a root")
      const teamName = "sibling-team"
      const createdTeam = await ownerB.calls.organization.createGroup({
        revision: groupsBefore.revision,
        parentId: root.id,
        name: teamName,
      })

      const listedDirectory = await waitFor(
        () => ownerA.calls.organization.searchEnterprisePeople({ query: "" }),
        (page) =>
          page.people.some((entry) =>
            entry.organizations.some((org) => org.organization === orgB.organizationId),
          ),
        abort,
        "org A directory lists org B person",
      )
      const personB = listedDirectory.people.find((entry) =>
        entry.organizations.some((org) => org.organization === orgB.organizationId),
      )
      assert.ok(personB, "org B person appears in org A directory")

      const targeted = await ownerA.calls.organization.searchEnterprisePeople({
        query: ` ${personB.name.toUpperCase()} `,
      })
      assert.ok(
        targeted.people.some(
          (entry) =>
            entry.person === personB.person &&
            entry.organizations.some((org) => org.organization === orgB.organizationId),
        ),
        "targeted case-insensitive search finds sibling person",
      )

      const listedTeams = await waitFor(
        () =>
          ownerA.calls.organization.listEnterpriseTeams({
            organization: orgB.organizationId,
          }),
        (answer) =>
          answer.teams.some(
            (team) =>
              team.group === createdTeam.groupId &&
              team.name === teamName &&
              team.members === null,
          ),
        abort,
        "org A sees org B sibling team with null members while listed",
      )
      assert.equal(listedTeams.complete, true)

      const policyBefore = await ownerB.calls.organization.getPolicy()
      const hiddenSaved = await ownerB.calls.organization.setPolicy({
        revision: policyBefore.revision,
        rule: { directory: "hidden", sharingOut: true, sharingIn: true },
      })

      await waitFor(
        () => ownerA.calls.organization.searchEnterprisePeople({ query: "" }),
        (page) =>
          !page.people.some((entry) =>
            entry.organizations.some((org) => org.organization === orgB.organizationId),
          ),
        abort,
        "org B people disappear from org A directory once org B is hidden",
      )

      const hiddenSearch = await ownerA.calls.organization.searchEnterprisePeople({
        query: personB.name,
      })
      assert.equal(
        hiddenSearch.people.some((entry) => entry.person === personB.person),
        false,
        "hidden sibling person is not found by targeted search",
      )

      await waitFor(
        () =>
          ownerA.calls.organization.listEnterpriseTeams({
            organization: orgB.organizationId,
          }),
        (answer) => answer.teams.length === 0 && answer.complete === true,
        abort,
        "org B teams disappear from org A once org B is hidden",
      )

      await ownerB.calls.organization.setPolicy({
        revision: hiddenSaved.revision,
        rule: { directory: "listed", sharingOut: true, sharingIn: true },
      })

      await waitFor(
        () => ownerA.calls.organization.searchEnterprisePeople({ query: "" }),
        (page) =>
          page.people.some(
            (entry) =>
              entry.person === personB.person &&
              entry.organizations.some((org) => org.organization === orgB.organizationId),
          ),
        abort,
        "org B person reappears in org A directory once org B is listed again",
      )

      const relistedTeams = await waitFor(
        () =>
          ownerA.calls.organization.listEnterpriseTeams({
            organization: orgB.organizationId,
          }),
        (answer) =>
          answer.teams.some(
            (team) =>
              team.group === createdTeam.groupId &&
              team.name === teamName &&
              team.members === null,
          ),
        abort,
        "org B sibling team reappears in org A once org B is listed again",
      )
      assert.equal(relistedTeams.complete, true)
    } finally {
      await harness.calm()
    }
  },
)

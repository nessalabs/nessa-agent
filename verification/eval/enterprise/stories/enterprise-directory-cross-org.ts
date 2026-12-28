import assert from "node:assert/strict"
import {
  enterprise,
  enterpriseOf,
  story,
  waitFor,
  type PersonClient,
} from "../../src/index.ts"
import { signInHostedSession } from "../hosted-window.ts"
import { linkOrganizations } from "../linked-organizations.ts"

export default story(
  {
    rule: "ENTDIR-005",
    scenario: "hide-removes-from-search",
    needs: ["world.local", "enterprise.authority", "enterprise.link"],
    world: {
      gateway: enterprise({ linked: true, joined: false, secondOrg: true }),
    },
  },
  async ({ world, abort }) => {
    const harness = enterpriseOf(world)
    try {
      assert.ok(world.gateway, "world has a primary organization gateway")
      assert.ok(harness.secondOrg, "enterprise world includes a second organization")
      const [, { admin: ownerB, id: orgB }] = await linkOrganizations(
        world,
        [world.gateway.url, harness.secondOrg.url],
        abort,
      )

      const home = world.gateway.url
      const seenByA = async <T>(read: (admin: PersonClient) => Promise<T>) => {
        const { client } = await signInHostedSession(
          home,
          "admin_a",
          () => world.clock.wallNow(),
          "eval-directory",
        )
        return read(client).finally(() => client.close())
      }

      const groupsBefore = await ownerB.organization.listGroups()
      const root = groupsBefore.items.find((group) => group.parentId === null)
      assert.ok(root, "org B groups have a root")
      const teamName = "sibling-team"
      const createdTeam = await ownerB.organization.createGroup({
        ifRevision: groupsBefore.revision,
        parentId: root.groupId,
        name: teamName,
      })

      const listedDirectory = await waitFor(
        () =>
          seenByA((admin) => admin.organization.searchEnterprisePeople({ query: "" })),
        (page) =>
          page.items.some((entry) =>
            entry.organizations.some((org) => org.organization === orgB),
          ),
        abort,
        "org A directory lists org B person",
      )
      const personB = listedDirectory.items.find((entry) =>
        entry.organizations.some((org) => org.organization === orgB),
      )
      assert.ok(personB, "org B person appears in org A directory")

      const targeted = await seenByA((admin) =>
        admin.organization.searchEnterprisePeople({
          query: ` ${personB.name.toUpperCase()} `,
        }),
      )
      assert.ok(
        targeted.items.some(
          (entry) =>
            entry.person === personB.person &&
            entry.organizations.some((org) => org.organization === orgB),
        ),
        "targeted case-insensitive search finds sibling person",
      )

      const listedTeams = await waitFor(
        () =>
          seenByA((admin) =>
            admin.organization.listEnterpriseTeams({
              organization: orgB,
            }),
          ),
        (answer) =>
          answer.items.some(
            (team) =>
              team.group === createdTeam.groupId &&
              team.name === teamName &&
              team.members === null,
          ),
        abort,
        "org A sees org B sibling team with null members while listed",
      )
      assert.equal(listedTeams.complete, true)

      const policyBefore = await ownerB.organization.getPolicy()
      const hiddenSaved = await ownerB.organization.setPolicy({
        ifRevision: policyBefore.revision,
        rule: { directory: "hidden", sharingOut: true, sharingIn: true },
      })

      await waitFor(
        () =>
          seenByA((admin) => admin.organization.searchEnterprisePeople({ query: "" })),
        (page) =>
          !page.items.some((entry) =>
            entry.organizations.some((org) => org.organization === orgB),
          ),
        abort,
        "org B people disappear from org A directory once org B is hidden",
      )

      const hiddenSearch = await seenByA((admin) =>
        admin.organization.searchEnterprisePeople({
          query: personB.name,
        }),
      )
      assert.equal(
        hiddenSearch.items.some((entry) => entry.person === personB.person),
        false,
        "hidden sibling person is not found by targeted search",
      )

      await waitFor(
        () =>
          seenByA((admin) =>
            admin.organization.listEnterpriseTeams({
              organization: orgB,
            }),
          ),
        (answer) => answer.items.length === 0 && answer.complete === true,
        abort,
        "org B teams disappear from org A once org B is hidden",
      )

      await ownerB.organization.setPolicy({
        ifRevision: hiddenSaved.revision,
        rule: { directory: "listed", sharingOut: true, sharingIn: true },
      })

      await waitFor(
        () =>
          seenByA((admin) => admin.organization.searchEnterprisePeople({ query: "" })),
        (page) =>
          page.items.some(
            (entry) =>
              entry.person === personB.person &&
              entry.organizations.some((org) => org.organization === orgB),
          ),
        abort,
        "org B person reappears in org A directory once org B is listed again",
      )

      const relistedTeams = await waitFor(
        () =>
          seenByA((admin) =>
            admin.organization.listEnterpriseTeams({
              organization: orgB,
            }),
          ),
        (answer) =>
          answer.items.some(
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

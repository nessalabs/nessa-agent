import assert from "node:assert/strict"
import { gateway, person, story, waitFor } from "../../src/index.ts"
import { teamWith } from "../team-work.ts"

export default story(
  {
    rule: "ENTDIR-008",
    scenario: "own-teams-in-enterprise-of-one",
    needs: ["world.local", "enterprise.status"],
    world: {
      gateway: gateway.local({ native: true }),
      people: { owner: person({ role: "owner" }), ada: person() },
    },
  },
  async ({ people, abort }) => {
    const owner = await people.owner.client()
    const ada = await people.ada.client()
    const status = await owner.calls.organization.getEnterprise()
    const own = status.organizations.find((row) => row.yours)
    assert.ok(own, "the gateway's own organization is in its enterprise")
    const { groupId } = await teamWith(owner, people.ada.membershipId)
    const everyone = await waitFor(
      () => ada.calls.organization.searchEnterprisePeople({ query: "" }),
      (page) => page.people.length >= 2,
      abort,
      "both members to be bound into the enterprise of one",
    )
    const known = new Set(everyone.people.map((row) => row.person))
    const teams = await waitFor(
      () =>
        ada.calls.organization.listEnterpriseTeams({ organization: own.organizationId }),
      (answer) =>
        answer.teams.some((team) => team.group === groupId && team.members?.length === 1),
      abort,
      "the new team with its member",
    )
    assert.equal(teams.complete, true)
    const team = teams.teams.find((entry) => entry.group === groupId)
    assert.equal(team?.name, "team", "the team as the registry names it now")
    for (const member of team?.members ?? [])
      assert.ok(known.has(member), "a team member is named by their enterprise id")
    const other = await ada.calls.organization.listEnterpriseTeams({
      organization: "no-such-organization",
    })
    assert.deepEqual(
      other,
      { teams: [], complete: true },
      "an organization the view does not name has no teams",
    )
  },
)

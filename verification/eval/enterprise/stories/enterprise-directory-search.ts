import assert from "node:assert/strict"
import { gateway, person, story, waitFor } from "../../src/index.ts"

export default story(
  {
    rule: "ENTDIR-004",
    scenario: "search-in-enterprise-of-one",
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
    const everyone = await waitFor(
      () => ada.calls.organization.searchEnterprisePeople({ query: "" }),
      (page) => page.people.length >= 2,
      abort,
      "both members to be bound into the enterprise of one",
    )
    assert.equal(everyone.after, null, "two people fit one page")
    for (const row of everyone.people) {
      assert.equal(row.standing, "active")
      assert.deepEqual(
        row.organizations.map((entry) => entry.organization),
        [own.organizationId],
        "a member of an enterprise of one is listed with their own organization",
      )
    }
    const names = everyone.people.map((row) => row.name.toLowerCase())
    assert.deepEqual(names, [...names].sort(), "a page is sorted by name")
    const first = everyone.people[0]
    assert.ok(first)
    const found = await owner.calls.organization.searchEnterprisePeople({
      query: ` ${first.name.toUpperCase()} `,
    })
    assert.ok(
      found.people.some((row) => row.person === first.person),
      "the query matches a name with case and surrounding spaces ignored",
    )
    const none = await owner.calls.organization.searchEnterprisePeople({
      query: "nobody-has-this-name",
    })
    assert.deepEqual(none, { people: [], after: null })
    await assert.rejects(
      owner.calls.organization.searchEnterprisePeople({
        query: "",
        after: "not-a-cursor",
      }),
      (error: unknown) => /invalid_request/.test(String(error)),
      "a cursor a page did not answer is refused",
    )
  },
)

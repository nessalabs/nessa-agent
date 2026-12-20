import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import {
  enterprise,
  enterpriseOf,
  mock,
  person,
  story,
  waitFor,
} from "../../src/index.ts"

export default story(
  {
    rule: "VISIT-006",
    scenario: "visitor-opens-shared-chat",
    needs: ["world.local", "enterprise.authority", "enterprise.link", "agent.mock"],
    world: {
      gateway: enterprise({ joined: true, secondOrg: true }),
      people: { owner: person({ role: "owner" }) },
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, agents, abort }) => {
    const harness = enterpriseOf(world)
    try {
      assert.ok(harness.secondOrg, "enterprise world includes a second organization")
      const ownerA = await people.owner.client()
      const ownerB = await harness.secondOrg.owner()

      const statusA = await waitFor(
        () => ownerA.enterprise.status(),
        (status) =>
          status.organizations.filter((org) => org.state === "joined").length >= 2,
        abort,
        "org A sees both joined organizations",
      )
      const orgA = statusA.organizations.find((org) => org.yours)
      assert.ok(orgA, "org A identifies itself")

      await waitFor(
        () => ownerB.enterprise.status(),
        (status) =>
          status.organizations.filter((org) => org.state === "joined").length >= 2,
        abort,
        "org B sees both joined organizations",
      )

      const directory = await waitFor(
        () => ownerB.enterprise.searchPeople({ query: "" }),
        (page) =>
          page.people.some((entry) =>
            entry.organizations.some((org) => org.organization === orgA.organizationId),
          ),
        abort,
        "org B directory lists org A person",
      )
      const personA = directory.people.find((entry) =>
        entry.organizations.some((org) => org.organization === orgA.organizationId),
      )
      assert.ok(personA, "org A person is visible in org B directory")

      const conversationId = randomUUID()
      await ownerB.conversation.create({ conversationId, agent: agents.codex.kind })
      const resource = { kind: "conversation" as const, id: conversationId }
      const subject = {
        kind: "person" as const,
        id: personA.person,
        organizationId: orgA.organizationId,
      }

      const granted = await ownerB.shares.grant({
        requestId: `${conversationId}-grant`,
        resource,
        subject,
        access: "use",
      })
      assert.equal(granted.applied, true, "cross-org enterprise share grant commits")

      const listed = await ownerB.shares.list(resource)
      assert.ok(
        listed.shares.some(
          (share) =>
            share.subject.id === subject.id &&
            share.subject.organizationId === subject.organizationId,
        ),
        "cross-org share appears in resource share list",
      )

      const revoked = await ownerB.shares.revoke({
        requestId: `${conversationId}-revoke`,
        resource,
        subject,
      })
      assert.equal(revoked.applied, true, "cross-org enterprise share revoke commits")
    } finally {
      await harness.calm()
    }
  },
)

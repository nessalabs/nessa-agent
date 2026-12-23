import assert from "node:assert/strict"
import {
  gateway,
  HOSTED_DIRECTORY_RECORD,
  HOSTED_IDENTITY_RECORD,
  person,
  story,
  type HostedDirectoryRow,
  type HostedIdentityRow,
} from "../../src/index.ts"

export default story(
  {
    rule: "EVALWORLD-019",
    scenario: "hosted-gateway-admin-and-member",
    needs: ["world.hosted", "people.many", "records.read"],
    world: {
      gateway: gateway.hosted(),
      people: {
        owner: person({ role: "owner" }),
        ada: person({ role: "admin" }),
        bea: person({ role: "member" }),
      },
    },
  },
  async ({ world, people }) => {
    const health = await world.records.last<{ status: number }>("gateway.health")
    assert.equal(health?.value.status, 200)

    const identity = await world.records.last<HostedIdentityRow>(HOSTED_IDENTITY_RECORD)
    assert.equal(identity?.value.status, 200)
    assert.ok(identity?.value.issuer, "hosted gateway describes its issuer")
    assert.ok(identity?.value.clientId, "hosted gateway describes its client id")
    assert.ok(identity?.value.organizationId, "hosted gateway describes its organization")

    const directory = await world.records.last<HostedDirectoryRow>(
      HOSTED_DIRECTORY_RECORD,
    )
    assert.equal(directory?.value.provider, "workos")
    assert.deepEqual(directory?.value.members.map((member) => member.role).sort(), [
      "admin",
      "member",
    ])

    assert.match(people.ada.principalId, /^pe_/)
    assert.match(people.bea.principalId, /^pe_/)
    assert.notEqual(people.ada.principalId, people.owner.principalId)
    assert.notEqual(people.ada.principalId, people.bea.principalId)

    const ada = await people.ada.client()
    const listed = await ada.calls.organization.listGroups()
    const root = listed.groups.find((group) => group.parentId === null)
    assert.ok(root, "hosted admin sees the organization root group")
    const created = await ada.calls.organization.createGroup({
      revision: listed.revision,
      parentId: root.id,
      name: "hosted-team",
    })
    assert.ok(created.groupId, "hosted admin can create a group")

    const bea = await people.bea.client()
    await assert.rejects(
      bea.calls.organization.createGroup({
        revision: created.revision,
        parentId: root.id,
        name: "member-team",
      }),
      "hosted member cannot create a group",
    )
  },
)

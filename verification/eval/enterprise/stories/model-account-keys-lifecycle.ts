import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story } from "../../src/index.ts"
import { withModelProvider } from "../fake-model-probe.ts"
import { refusalCode } from "../group-turns.ts"

export default story(
  {
    rule: "MACC-001",
    scenario: "set-read-and-clear-a-team-key",
    needs: ["world.local", "agent.mock"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, seed }) => {
    await withModelProvider(world, async (provider) => {
      const admin = await people.owner.client()
      const tag = `keys-${seed}-${randomUUID()}`

      const listed = await admin.organization.listGroups()
      const root = listed.items.find((group) => group.parentId === null)
      assert.ok(root, "organization has a root group")
      const team = (
        await admin.organization.createGroup({
          ifRevision: listed.revision,
          parentId: root.groupId,
          name: `${tag} team`,
        })
      ).groupId

      const organization = await admin.account.listModelKeys({ groupId: root.groupId })
      const before = await admin.account.listModelKeys({ groupId: team })
      assert.equal(before.items.length, 0)
      assert.equal(before.fallsBackToOrganization, organization.items.length > 0)

      const revokedKey = provider.key(`${tag}-refused`)
      provider.revoke(revokedKey)
      assert.equal(
        await refusalCode(
          admin.account.setModelKey(
            {
              ifRevision: before.revision,
              groupId: team,
              provider: "anthropic",
              apiKey: revokedKey,
            },
            { requestId: `${tag}-bad` },
          ),
        ),
        "model_key_rejected",
        "a key refused by the provider probe is refused model_key_rejected",
      )
      const unchanged = await admin.account.listModelKeys({ groupId: team })
      assert.equal(unchanged.revision, before.revision)
      assert.equal(unchanged.items.length, 0)

      const key = provider.key(`${tag}-team`)
      const set = await admin.account.setModelKey(
        {
          ifRevision: before.revision,
          groupId: team,
          provider: "anthropic",
          apiKey: key,
        },
        { requestId: `${tag}-set` },
      )
      assert.equal(set.applied, true)
      assert.equal(set.revision, before.revision + 1)

      const retried = await admin.account.setModelKey(
        {
          ifRevision: before.revision,
          groupId: team,
          provider: "anthropic",
          apiKey: key,
        },
        { requestId: `${tag}-set` },
      )
      assert.equal(retried.applied, false)
      assert.equal(retried.revision, set.revision)

      assert.equal(
        await refusalCode(
          admin.account.setModelKey(
            {
              ifRevision: set.revision,
              groupId: team,
              provider: "anthropic",
              apiKey: provider.key(`${tag}-other`),
            },
            { requestId: `${tag}-set` },
          ),
        ),
        "request_reused",
        "reusing a request id with a different key is refused request_reused",
      )

      assert.equal(
        await refusalCode(
          admin.account.setModelKey(
            {
              ifRevision: before.revision,
              groupId: team,
              provider: "openai",
              apiKey: key,
            },
            { requestId: `${tag}-stale` },
          ),
        ),
        "revision_moved",
        "setKey from an older revision is refused revision_moved",
      )

      assert.equal(
        await refusalCode(admin.account.listModelKeys({ groupId: `grp-${tag}` })),
        "group_not_found",
        "modelKeys.list for an unknown group is refused group_not_found",
      )

      const held = await admin.account.listModelKeys({ groupId: team })
      assert.deepEqual(held.items, ["anthropic"])
      assert.equal(held.fallsBackToOrganization, organization.items.includes("openai"))

      const { revision: deleteRev } = await admin.organization.listGroups()
      assert.equal(
        await refusalCode(
          admin.organization.deleteGroup({ ifRevision: deleteRev, groupId: team }),
        ),
        "group_owns_resources",
        "deleting a team that holds a model key is refused group_owns_resources",
      )

      const cleared = await admin.account.deleteModelKey(
        { ifRevision: held.revision, groupId: team, provider: "anthropic" },
        { requestId: `${tag}-clear` },
      )
      assert.equal(cleared.applied, true)
      assert.equal(cleared.revision, held.revision + 1)

      const after = await admin.account.listModelKeys({ groupId: team })
      assert.deepEqual(after.items, [])

      const { revision: finalRev } = await admin.organization.listGroups()
      await admin.organization.deleteGroup({ ifRevision: finalRev, groupId: team })
    })
  },
)

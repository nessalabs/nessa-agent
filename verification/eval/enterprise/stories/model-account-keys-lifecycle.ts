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

      const listed = await admin.calls.organization.listGroups()
      const root = listed.groups.find((group) => group.parentId === null)
      assert.ok(root, "organization has a root group")
      const team = (
        await admin.calls.organization.createGroup({
          revision: listed.revision,
          parentId: root.id,
          name: `${tag} team`,
        })
      ).groupId

      const organization = await admin.calls.account.listModelKeys({ groupId: root.id })
      const before = await admin.calls.account.listModelKeys({ groupId: team })
      assert.equal(before.keys.length, 0)
      assert.equal(before.fallsBackToOrganization, organization.keys.length > 0)

      const revokedKey = provider.key(`${tag}-refused`)
      provider.revoke(revokedKey)
      assert.equal(
        await refusalCode(
          admin.calls.account.setModelKey(
            {
              revision: before.revision,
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
      const unchanged = await admin.calls.account.listModelKeys({ groupId: team })
      assert.equal(unchanged.revision, before.revision)
      assert.equal(unchanged.keys.length, 0)

      const key = provider.key(`${tag}-team`)
      const set = await admin.calls.account.setModelKey(
        { revision: before.revision, groupId: team, provider: "anthropic", apiKey: key },
        { requestId: `${tag}-set` },
      )
      assert.equal(set.applied, true)
      assert.equal(set.revision, before.revision + 1)

      const retried = await admin.calls.account.setModelKey(
        { revision: before.revision, groupId: team, provider: "anthropic", apiKey: key },
        { requestId: `${tag}-set` },
      )
      assert.equal(retried.applied, false)
      assert.equal(retried.revision, set.revision)

      assert.equal(
        await refusalCode(
          admin.calls.account.setModelKey(
            {
              revision: set.revision,
              groupId: team,
              provider: "anthropic",
              apiKey: provider.key(`${tag}-other`),
            },
            { requestId: `${tag}-set` },
          ),
        ),
        "invalid_request",
        "reusing a request id with a different key is refused invalid_request",
      )

      assert.equal(
        await refusalCode(
          admin.calls.account.setModelKey(
            { revision: before.revision, groupId: team, provider: "openai", apiKey: key },
            { requestId: `${tag}-stale` },
          ),
        ),
        "revision_conflict",
        "setKey from an older revision is refused revision_conflict",
      )

      assert.equal(
        await refusalCode(admin.calls.account.listModelKeys({ groupId: `grp-${tag}` })),
        "group_not_found",
        "modelAccount.get for an unknown group is refused group_not_found",
      )

      const held = await admin.calls.account.listModelKeys({ groupId: team })
      assert.deepEqual(held.keys, ["anthropic"])
      assert.equal(held.fallsBackToOrganization, organization.keys.includes("openai"))

      const { revision: deleteRev } = await admin.calls.organization.listGroups()
      assert.equal(
        await refusalCode(
          admin.calls.organization.deleteGroup({ revision: deleteRev, groupId: team }),
        ),
        "group_owns_resources",
        "deleting a team that holds a model key is refused group_owns_resources",
      )

      const cleared = await admin.calls.account.deleteModelKey(
        { revision: held.revision, groupId: team, provider: "anthropic" },
        { requestId: `${tag}-clear` },
      )
      assert.equal(cleared.applied, true)
      assert.equal(cleared.revision, held.revision + 1)

      const after = await admin.calls.account.listModelKeys({ groupId: team })
      assert.deepEqual(after.keys, [])

      const { revision: finalRev } = await admin.calls.organization.listGroups()
      await admin.calls.organization.deleteGroup({ revision: finalRev, groupId: team })
    })
  },
)

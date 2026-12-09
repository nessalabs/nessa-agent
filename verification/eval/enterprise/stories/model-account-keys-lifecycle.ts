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

      const listed = await admin.groups.list()
      const root = listed.groups.find((group) => group.parentId === null)
      assert.ok(root, "organization has a root group")
      const team = (await admin.groups.create(listed.revision, root.id, `${tag} team`))
        .groupId

      const organization = await admin.modelAccounts.get(root.id)
      const before = await admin.modelAccounts.get(team)
      assert.equal(before.keys.length, 0)
      assert.equal(before.fallsBackToOrganization, organization.keys.length > 0)

      const revokedKey = provider.key(`${tag}-refused`)
      provider.revoke(revokedKey)
      assert.equal(
        await refusalCode(
          admin.modelAccounts.setKey(
            `${tag}-bad`,
            before.revision,
            team,
            "anthropic",
            revokedKey,
          ),
        ),
        "model_key_rejected",
        "a key refused by the provider probe is refused model_key_rejected",
      )
      const unchanged = await admin.modelAccounts.get(team)
      assert.equal(unchanged.revision, before.revision)
      assert.equal(unchanged.keys.length, 0)

      const key = provider.key(`${tag}-team`)
      const set = await admin.modelAccounts.setKey(
        `${tag}-set`,
        before.revision,
        team,
        "anthropic",
        key,
      )
      assert.equal(set.applied, true)
      assert.equal(set.revision, before.revision + 1)

      const retried = await admin.modelAccounts.setKey(
        `${tag}-set`,
        before.revision,
        team,
        "anthropic",
        key,
      )
      assert.equal(retried.applied, false)
      assert.equal(retried.revision, set.revision)

      assert.equal(
        await refusalCode(
          admin.modelAccounts.setKey(
            `${tag}-set`,
            set.revision,
            team,
            "anthropic",
            provider.key(`${tag}-other`),
          ),
        ),
        "invalid_request",
        "reusing a request id with a different key is refused invalid_request",
      )

      assert.equal(
        await refusalCode(
          admin.modelAccounts.setKey(
            `${tag}-stale`,
            before.revision,
            team,
            "openai",
            key,
          ),
        ),
        "revision_conflict",
        "setKey from an older revision is refused revision_conflict",
      )

      assert.equal(
        await refusalCode(admin.modelAccounts.get(`grp-${tag}`)),
        "group_not_found",
        "modelAccount.get for an unknown group is refused group_not_found",
      )

      const held = await admin.modelAccounts.get(team)
      assert.deepEqual(held.keys, ["anthropic"])
      assert.equal(held.fallsBackToOrganization, organization.keys.includes("openai"))

      const { revision: deleteRev } = await admin.groups.list()
      assert.equal(
        await refusalCode(admin.groups.delete(deleteRev, team)),
        "group_owns_resources",
        "deleting a team that holds a model key is refused group_owns_resources",
      )

      const cleared = await admin.modelAccounts.clearKey(
        `${tag}-clear`,
        held.revision,
        team,
        "anthropic",
      )
      assert.equal(cleared.applied, true)
      assert.equal(cleared.revision, held.revision + 1)

      const after = await admin.modelAccounts.get(team)
      assert.deepEqual(after.keys, [])

      const { revision: finalRev } = await admin.groups.list()
      await admin.groups.delete(finalRev, team)
    })
  },
)

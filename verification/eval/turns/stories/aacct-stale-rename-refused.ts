import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, story } from "../../src/index.ts"
import { ACCOUNT_AGENTS } from "../records/agent-account-folders.ts"

export default story(
  {
    rule: "AACCT-002",
    scenario: "stale-rename-refused",
    needs: ["world.local", "agent.mock"],
    world: {
      gateway: gateway.local(),
      agents: ACCOUNT_AGENTS,
    },
  },
  async ({ people }) => {
    const client = await people.owner.client()
    try {
      const accounts = client.agentAccounts
      const home = await accounts.add("codex", "Home", "folder", randomUUID())
      const renamed = await accounts.rename("codex", home.id, "Personal", home.revision)
      assert.equal(
        renamed.revision,
        home.revision + 1,
        "a rename did not move the revision",
      )
      await assert.rejects(accounts.rename("codex", home.id, "Old", home.revision), {
        code: "revision_conflict",
      })
      const row = (await accounts.list()).accounts.find((one) => one.id === home.id)
      assert.equal(row?.label, "Personal", "a stale rename changed the label")

      const key = await accounts.add("claude", "Key", "apiKey", randomUUID())
      assert.equal(key.keySet, false, "a new API key account says it has a key")
      await assert.rejects(accounts.signInCommand("claude", key.id), {
        code: "invalid_request",
      })
      const secret = `sk-eval-${randomUUID()}`
      const change = randomUUID()
      const keyed = await accounts
        .setKey("claude", key.id, secret, key.revision, change)
        .catch((error: { code?: string }) => {
          assert.equal(error.code, "account_store_unavailable", String(error))
          return undefined
        })
      const listed = JSON.stringify(await accounts.list())
      assert.ok(!listed.includes(secret), "agentAccount.list answered the key back")
      if (keyed === undefined) {
        const kept = (await accounts.list()).accounts.find((one) => one.id === key.id)
        assert.equal(
          kept?.keySet,
          false,
          "a key the gateway could not keep marked the account",
        )
        assert.equal(
          kept?.revision,
          key.revision,
          "a key the gateway could not keep moved the revision",
        )
      } else {
        assert.equal(keyed.keySet, true)
        assert.equal(keyed.revision, key.revision + 1)
        assert.ok(!JSON.stringify(keyed).includes(secret), "setKey answered the key back")
        const again = await accounts.setKey(
          "claude",
          key.id,
          secret,
          key.revision,
          change,
        )
        assert.equal(
          again.revision,
          keyed.revision,
          "a retried key change changed it again",
        )
        await assert.rejects(
          accounts.setKey("claude", key.id, `${secret}-other`, key.revision, change),
          { code: "invalid_request" },
        )
        await assert.rejects(
          accounts.setKey(
            "claude",
            key.id,
            `${secret}-stale`,
            key.revision,
            randomUUID(),
          ),
          { code: "revision_conflict" },
        )
      }
      await assert.rejects(
        accounts.setKey("codex", home.id, secret, renamed.revision, randomUUID()),
        { code: "invalid_request" },
      )
    } finally {
      client.close()
    }
  },
)

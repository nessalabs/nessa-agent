import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story } from "../../src/index.ts"

export default story(
  {
    rule: "AACCT-002",
    scenario: "stale-rename-refused",
    needs: ["world.local"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people }) => {
    const accounts = (await people.owner.client()).agentAccounts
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
    assert.equal(row?.revision, renamed.revision, "a stale rename moved the revision")

    const key = await accounts.add("claude", "Key", "apiKey", randomUUID())
    assert.equal(key.keySet, false, "a new API key account says it has a key")
    await assert.rejects(
      accounts.setKey("claude", key.id, "sk-stale", key.revision - 1, randomUUID()),
      { code: "revision_conflict" },
    )
    await assert.rejects(
      accounts.setKey("claude", key.id, "sk-eval", key.revision, randomUUID()),
      { code: "account_store_unavailable" },
    )
    const listed = await accounts.list()
    const kept = listed.accounts.find((one) => one.id === key.id)
    assert.equal(kept?.revision, key.revision, "a refused key change moved the revision")
    assert.equal(kept?.keySet, false, "a refused key change set a key")
    assert.ok(
      !JSON.stringify(listed).includes("sk-"),
      "the account list answers a key back",
    )
  },
)

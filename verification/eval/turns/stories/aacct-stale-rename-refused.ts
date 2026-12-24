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
    const accounts = (await people.owner.app()).calls.agents
    const home = await accounts.addAccount(
      { agent: "codex", label: "Home", kind: "folder" },
      { requestId: randomUUID() },
    )
    const renamed = await accounts.renameAccount({
      agent: "codex",
      id: home.id,
      label: "Personal",
      expectedRevision: home.revision,
    })
    assert.equal(
      renamed.revision,
      home.revision + 1,
      "a rename did not move the revision",
    )
    await assert.rejects(
      accounts.renameAccount({
        agent: "codex",
        id: home.id,
        label: "Old",
        expectedRevision: home.revision,
      }),
      {
        code: "revision_conflict",
      },
    )
    const row = (await accounts.listAccounts()).accounts.find((one) => one.id === home.id)
    assert.equal(row?.label, "Personal", "a stale rename changed the label")
    assert.equal(row?.revision, renamed.revision, "a stale rename moved the revision")

    const key = await accounts.addAccount(
      { agent: "claude", label: "Key", kind: "apiKey" },
      { requestId: randomUUID() },
    )
    assert.equal(key.keySet, false, "a new API key account says it has a key")
    const keyRenamed = await accounts.renameAccount({
      agent: "claude",
      id: key.id,
      label: "Team key",
      expectedRevision: key.revision,
    })
    await assert.rejects(
      accounts.setAccountKey(
        { agent: "claude", id: key.id, key: "sk-stale", expectedRevision: key.revision },
        { requestId: randomUUID() },
      ),
      { code: "revision_conflict" },
    )
    const kept = (await accounts.listAccounts()).accounts.find((one) => one.id === key.id)
    assert.equal(
      kept?.revision,
      keyRenamed.revision,
      "a stale key change moved the revision",
    )
    assert.equal(kept?.keySet, false, "a stale key change set a key")
  },
)

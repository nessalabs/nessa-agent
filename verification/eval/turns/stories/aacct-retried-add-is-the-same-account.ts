import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story } from "../../src/index.ts"

export default story(
  {
    rule: "AACCT-001",
    scenario: "retried-add-is-the-same-account",
    needs: ["world.local"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex() },
    },
  },
  async ({ people }) => {
    const client = await people.owner.app()
    const accounts = client.agents
    const attempt = randomUUID()
    const first = await accounts.addAccount(
      { agent: "codex", label: "Home", kind: "folder" },
      { requestId: attempt },
    )
    const retried = await accounts.addAccount(
      { agent: "codex", label: "Home", kind: "folder" },
      { requestId: attempt },
    )
    assert.equal(
      retried.accountId,
      first.accountId,
      "a retry of one add made a second account",
    )
    await accounts.renameAccount({
      agent: "codex",
      accountId: first.accountId,
      label: "Personal",
      ifRevision: first.revision,
    })
    const late = await accounts.addAccount(
      { agent: "codex", label: "Home", kind: "folder" },
      { requestId: attempt },
    )
    assert.equal(
      late.accountId,
      first.accountId,
      "a retry after a rename made another account",
    )
    assert.equal(late.label, "Personal", "a retry after a rename undid the rename")
    await assert.rejects(
      accounts.addAccount(
        { agent: "codex", label: "Personal", kind: "folder" },
        { requestId: attempt },
      ),
      {
        code: "invalid_request",
      },
    )
    const codex = (await accounts.listAccounts()).items.filter(
      (row) => row.agent === "codex",
    )
    assert.equal(codex.filter((row) => row.accountId === first.accountId).length, 1)
    assert.equal(codex.length, 2, "only default and the one added account are listed")
  },
)

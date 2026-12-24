import assert from "node:assert/strict"
import { mkdirSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { randomUUID } from "node:crypto"
import type { ClientGroups } from "@nessa/client/internal"
import { gateway, mock, story } from "../../src/index.ts"

type Accounts = Pick<ClientGroups["agents"], "getAccountSignInCommand">

const CUSTOM_PROVIDER = `model_provider = "corp"

[model_providers.corp]
name = "Corp"
base_url = "http://127.0.0.1:9/v1"
`

async function expectSignIn(
  accounts: Accounts,
  id: string,
  program: string | undefined,
): Promise<readonly string[]> {
  if (program === undefined) {
    await assert.rejects(
      accounts.getAccountSignInCommand({ agent: "codex", accountId: id }),
      {
        code: "agent_not_installed",
      },
    )
    return []
  }
  const command = await accounts.getAccountSignInCommand({
    agent: "codex",
    accountId: id,
  })
  assert.equal(command.program, program, "sign-in runs the program the gateway resolved")
  assert.deepEqual(command.args, ["login"])
  return command.environment.map((variable) => variable.name)
}

export default story(
  {
    rule: "HOSTRT-010",
    scenario: "no-sign-in-for-third-party",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people }) => {
    const client = await people.owner.app()
    const runtime = (await client.agents.listRuntimes()).items.find(
      (each) => each.agent === "codex",
    )
    const program = runtime?.state === "ready" ? runtime.path : undefined
    const accounts = client.agents

    await expectSignIn(accounts, "default", program)
    const work = await accounts.addAccount(
      { agent: "codex", label: "Work", kind: "folder" },
      { requestId: randomUUID() },
    )
    const folderVariables = await expectSignIn(accounts, work.accountId, program)
    if (program !== undefined) assert.deepEqual(folderVariables, ["CODEX_HOME"])

    const home = join(world.server.directory, "home", ".codex")
    mkdirSync(home, { recursive: true })
    writeFileSync(join(home, "config.toml"), CUSTOM_PROVIDER)
    await assert.rejects(
      accounts.getAccountSignInCommand({ agent: "codex", accountId: "default" }),
      {
        code: "agent_signs_in_with_its_provider",
      },
    )
    await expectSignIn(accounts, work.accountId, program)
  },
)

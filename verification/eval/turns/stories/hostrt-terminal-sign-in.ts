import assert from "node:assert/strict"
import { mkdirSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { randomUUID } from "node:crypto"
import type { AgentAccountsApi } from "@nessa/client"
import { gateway, mock, story } from "../../src/index.ts"

type Accounts = Pick<AgentAccountsApi, "signInCommand">

async function expectSignIn(
  accounts: Accounts,
  id: string,
  program: string | undefined,
): Promise<readonly string[]> {
  if (program === undefined) {
    await assert.rejects(accounts.signInCommand("claude", id), {
      code: "agent_not_installed",
    })
    return []
  }
  const command = await accounts.signInCommand("claude", id)
  assert.equal(command.program, program, "sign-in runs the program the gateway resolved")
  assert.deepEqual(command.args, ["auth", "login"])
  return command.environment.map((variable) => variable.name)
}

export default story(
  {
    rule: "HOSTRT-010",
    scenario: "no-sign-in-for-third-party",
    needs: ["world.local", "agent.mock", "agent.mock.claude"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people }) => {
    const client = await people.owner.app()
    const runtime = (await client.agents.runtimeStatus()).agents.find(
      (each) => each.agent === "claude",
    )
    const program = runtime?.state === "ready" ? runtime.path : undefined
    const accounts = client.agentAccounts

    assert.deepEqual(await expectSignIn(accounts, "default", program), [])
    const work = await accounts.add("claude", "Work", "folder", randomUUID())
    const folderVariables = await expectSignIn(accounts, work.id, program)
    if (program !== undefined) assert.deepEqual(folderVariables, ["CLAUDE_CONFIG_DIR"])

    const account = join(world.server.directory, "home", ".claude")
    mkdirSync(account, { recursive: true })
    writeFileSync(
      join(account, "settings.json"),
      JSON.stringify({ env: { CLAUDE_CODE_USE_BEDROCK: "1" } }),
    )
    await assert.rejects(accounts.signInCommand("claude", "default"), {
      code: "agent_signs_in_with_its_provider",
    })
    await expectSignIn(accounts, work.id, program)
  },
)

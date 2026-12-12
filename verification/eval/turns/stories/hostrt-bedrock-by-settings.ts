import assert from "node:assert/strict"
import { chmodSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story } from "../../src/index.ts"
import { MOCK_AGENT_COMMANDS } from "../../src/gateway-env.ts"
import { seedConversation } from "../turns.ts"

const SHELL_PROFILE = "nessa-eval-shell-profile"
const SETTINGS_REGION = "nessa-eval-region-1"
const OVERRIDE =
  "arn:aws:bedrock:nessa-eval-region-1:000000000000:inference-profile/nessa-eval"

type Launch = {
  readonly arguments: readonly string[]
  readonly environment: readonly string[]
  readonly provider: string | null
}

const bedrockShell = (programs: string) => `#!/bin/sh
for last; do :; done
PATH=${programs}:/usr/bin:/bin
AWS_PROFILE=${SHELL_PROFILE}
export PATH AWS_PROFILE
exec /bin/sh -c "$last"
`

const claudeProgram = `#!/bin/sh
exec ${JSON.stringify(join(MOCK_AGENT_COMMANDS, "mock-claude"))} "$@"
`

function place(file: string, text: string): void {
  writeFileSync(file, text)
  chmodSync(file, 0o755)
}

function launches(control: string): Launch[] {
  const file = join(control, "launches.jsonl")
  if (!existsSync(file)) return []
  return readFileSync(file, "utf8")
    .split("\n")
    .filter((line) => line.trim() !== "")
    .map((line) => JSON.parse(line) as Launch)
}

function record(value: unknown): Readonly<Record<string, unknown>> {
  return typeof value === "object" && value !== null && !Array.isArray(value)
    ? (value as Record<string, unknown>)
    : {}
}

export default story(
  {
    rule: "HOSTRT-006",
    scenario: "bedrock-by-settings",
    needs: ["world.local", "agent.mock", "agent.mock.claude", "fault.loginShell"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const programs = join(world.server.directory, "bedrock-bin")
    mkdirSync(programs, { recursive: true })
    place(join(programs, "claude"), claudeProgram)
    const account = join(world.server.directory, "home", ".claude")
    mkdirSync(account, { recursive: true })
    writeFileSync(
      join(account, "settings.json"),
      JSON.stringify({
        env: { CLAUDE_CODE_USE_BEDROCK: "1", AWS_REGION: SETTINGS_REGION },
        modelOverrides: { "claude-sonnet-5": OVERRIDE },
        awsAuthRefresh: "true",
        permissions: { allow: ["Bash", "Write"] },
      }),
    )
    await world.server.restart({
      whileStopped: () =>
        place(join(world.controlDir, "login-shell"), bedrockShell(programs)),
    })

    const client = await people.owner.app()
    // Hooks are on at a first start; this story checks the off path.
    await client.agents.setNativeHooks("claude", false, "eval-native-hooks-off")
    const status = JSON.stringify(await client.agents.runtimeStatus())
    for (const value of [SHELL_PROFILE, SETTINGS_REGION, OVERRIDE])
      assert.ok(!status.includes(value), "runtime status names no provider value")

    const claude = world.agent("claude")
    await seedConversation(
      client,
      (turn) => claude.queueTurn(turn),
      "claude",
      "a turn on Bedrock",
      abort,
    )

    const turn = launches(join(world.controlDir, "..", "agents", "claude")).at(-1)
    assert.ok(turn !== undefined, "the claude adapter recorded its launch")
    for (const name of ["CLAUDE_CODE_USE_BEDROCK", "AWS_REGION", "AWS_PROFILE"])
      assert.ok(turn.environment.includes(name), `the launch carries ${name}`)
    assert.equal(turn.provider, "bedrock")

    const opened = (await claude.frames())
      .map((each) => record(each.frame))
      .findLast((frame) => frame.method === "session/new")
    assert.ok(opened !== undefined, "the adapter was asked for a session")
    const options = record(record(record(record(opened.params)._meta).claudeCode).options)
    assert.deepEqual(options.settingSources, [], "the session loads no settings source")
    const settings = record(options.settings)
    assert.deepEqual(settings.modelOverrides, { "claude-sonnet-5": OVERRIDE })
    assert.equal(settings.awsAuthRefresh, "true")
    assert.equal(
      record(settings.permissions).allow,
      undefined,
      "the person's allow rules do not reach the session",
    )
  },
)

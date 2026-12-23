import { chmodSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import type {
  AgentRuntimeStatus,
  AgentsRuntimeStatusResult,
} from "@nessa/client/internal"
import { waitFor, type PersonClient, type World } from "../src/index.ts"
import { MOCK_AGENT_COMMANDS } from "../src/gateway-env.ts"

export const SHELL_SECRET = "nessa-eval-shell-secret"
export const SETTINGS_MODEL = "nessa-eval-model"

const credentialShell = (programs: string) => `#!/bin/sh
for last; do :; done
PATH=${programs}:/usr/bin:/bin
AWS_ACCESS_KEY_ID=${SHELL_SECRET}
export PATH AWS_ACCESS_KEY_ID
exec /bin/sh -c "$last"
`

const claudeProgram = `#!/bin/sh
exec ${JSON.stringify(join(MOCK_AGENT_COMMANDS, "mock-claude"))} "$@"
`

function place(file: string, text: string): void {
  writeFileSync(file, text)
  chmodSync(file, 0o755)
}

export async function startWithNotes(world: World): Promise<void> {
  const programs = join(world.server.directory, "notes-bin")
  mkdirSync(programs, { recursive: true })
  place(join(programs, "claude"), claudeProgram)
  const account = join(world.server.directory, "home", ".claude")
  mkdirSync(account, { recursive: true })
  writeFileSync(
    join(account, "settings.json"),
    JSON.stringify({ env: { ANTHROPIC_MODEL: SETTINGS_MODEL } }),
  )
  await world.server.restart({
    whileStopped: () =>
      place(join(world.controlDir, "login-shell"), credentialShell(programs)),
  })
}

export async function claudeWithNotes(
  client: PersonClient,
  abort: AbortSignal,
): Promise<{
  readonly answer: AgentsRuntimeStatusResult
  readonly claude: AgentRuntimeStatus
}> {
  const claudeOf = (answer: AgentsRuntimeStatusResult) =>
    answer.agents.find((each) => each.agent === "claude")
  const answer = await waitFor(
    () => client.calls.agents.listRuntimes(),
    (each) =>
      (claudeOf(each)?.notes?.length ?? 0) > 0 &&
      each.agents.every((status) => status.state !== "resolving" && !status.provisional),
    abort,
    "claude's readiness notes, every agent settled",
  )
  const claude = claudeOf(answer)
  if (claude === undefined) throw new Error("runtime status lists no claude")
  return { answer, claude }
}

export function lastLaunchEnvironment(world: World): readonly string[] | undefined {
  const file = join(world.controlDir, "..", "agents", "claude", "launches.jsonl")
  if (!existsSync(file)) return undefined
  const last = readFileSync(file, "utf8")
    .split("\n")
    .filter((line) => line.trim() !== "")
    .at(-1)
  return last === undefined
    ? undefined
    : (JSON.parse(last) as { environment: readonly string[] }).environment
}

import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { agentHandle, agentLaunches } from "../src/agents.ts"
import type { AgentHandle } from "../src/api.ts"
import { mock } from "../src/fixtures.ts"
import { writeAgentConfig } from "../src/gateway-env.ts"
import { systemProcesses } from "../src/process.ts"

export type AgentSettings = {
  readonly folder: string
  readonly gatewayData: string
  readonly real: boolean
}

export function makeRepository(folder: string): void {
  if (existsSync(join(folder, ".git"))) return
  for (const args of [
    ["init", "-q", "-b", "main"],
    ["commit", "-q", "--allow-empty", "-m", "First"],
  ]) {
    const ran = systemProcesses().run(
      "git",
      [
        "-C",
        folder,
        "-c",
        "user.name=Nessa",
        "-c",
        "user.email=local@localhost",
        ...args,
      ],
      { PATH: process.env.PATH ?? "" },
      `outside-workspace-${process.pid}`,
    )
    if (ran.status !== 0) throw new Error(`could not make a git project: ${ran.stderr}`)
  }
}

export const WORKS_ON_A_NEW_MACHINE = [
  {
    do: "tool",
    title: "create_thread",
    call: {
      server: "nessa-agents",
      tool: "create_thread",
      arguments: {
        access: "auto",
        agent: "claude",
        message: "Say where you are",
        where: "new",
      },
    },
    save: "thread",
    keepErrors: true,
  },
  { do: "text", chunks: ["Nessa answered: ${thread}"] },
  { do: "end" },
]

export async function chosenAgents({
  folder,
  gatewayData,
  real,
}: AgentSettings): Promise<ReadonlyMap<string, AgentHandle>> {
  const config = join(gatewayData, "dev", "config.json")
  const kept = (existsSync(config) ? JSON.parse(readFileSync(config, "utf8")) : {}) as {
    agents?: { readonly mcpServers?: readonly unknown[] }
  }
  if (real) {
    if (!JSON.stringify(kept.agents ?? null).includes(folder)) return new Map()
    delete kept.agents
    writeFileSync(config, JSON.stringify(kept), { mode: 0o600 })
    return new Map()
  }
  const launches = await agentLaunches(
    { claude: mock.claude(), codex: mock.codex() },
    folder,
  )
  const workspace = join(gatewayData, "workspace")
  mkdirSync(workspace, { recursive: true, mode: 0o700 })
  makeRepository(workspace)
  writeAgentConfig(config, workspace, launches, kept.agents?.mcpServers)
  return new Map(
    await Promise.all(
      launches.map(
        async (launch) => [launch.name, await agentHandle(launch, () => true)] as const,
      ),
    ),
  )
}

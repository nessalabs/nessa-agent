import { dirname, join } from "node:path"
import { REAL_CLI_BINARIES } from "./agents.ts"
import { repoRoot } from "./capabilities.ts"
import { EVAL_BUILD_COMMAND } from "./gateway-env.ts"
import { systemProcesses } from "./process.ts"

const STEPS: readonly (readonly [name: string, folder: string, command: string])[] = [
  ...Object.entries(REAL_CLI_BINARIES).map(
    ([agent, binary]) =>
      [
        `the real ${agent} program`,
        join(repoRoot, dirname(binary), "../.."),
        "npm ci --no-audit --no-fund",
      ] as const,
  ),
  [
    "the gateway",
    repoRoot,
    "cargo build -p nessa-server --features nessa-server/terminals -p nessa-mcp",
  ],
  ["the gateway with stand-ins", repoRoot, EVAL_BUILD_COMMAND],
  ["the window", repoRoot, "pnpm eval:web"],
]

const env: Record<string, string> = {}
for (const [name, value] of Object.entries(process.env))
  if (value !== undefined) env[name] = value

const processes = systemProcesses()
let running: number | undefined
for (const signal of ["SIGINT", "SIGTERM"] as const)
  process.once(signal, () => {
    if (running !== undefined) processes.signalGroup(running, "SIGTERM")
    process.exit(1)
  })

for (const [name, cwd, command] of STEPS) {
  process.stdout.write(`eval: preparing ${name}\n`)
  const child = processes.spawn({
    command: "/bin/sh",
    args: ["-c", command],
    env,
    cwd,
    tag: `eval-prepare-${process.pid}`,
    onStdout: (chunk) => process.stdout.write(chunk),
    onStderr: (chunk) => process.stderr.write(chunk),
  })
  running = child.pid
  const { code, signal } = await child.exited
  running = undefined
  if (code !== 0) {
    process.stderr.write(
      `eval: ${name} was not prepared: ${command} ended with ${code ?? signal}\n`,
    )
    process.exit(1)
  }
}

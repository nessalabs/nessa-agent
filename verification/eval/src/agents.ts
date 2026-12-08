import { existsSync, mkdirSync, readFileSync, renameSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import type {
  AdversarialBehaviour,
  AgentFrame,
  AgentHandle,
  AgentKind,
  AgentLaunch,
  AgentSpec,
  ModelCall,
} from "./api.ts"
import { NotReachedError } from "./api.ts"

export const AGENT_HANDLES = true

export const AGENT_MODELS: Readonly<Record<AgentKind, string>> = {
  claude: "claude-sonnet-5",
  codex: "gpt-5.6-terra",
  opencode: "opencode/nemotron-3-ultra-free",
  kiro: "kiro_planner",
}

const STAGED_ENTRY: ReadonlySet<AgentKind> = new Set(["claude", "codex"])

export const CONTROL = {
  nextTurn: "next-turn.json",
  faults: "faults.json",
  calls: "calls.jsonl",
  frames: "frames.jsonl",
} as const

type MockAgents = {
  mockAgent(
    agent: AgentKind,
    options: { control?: string; assumeSignedIn?: boolean },
  ): { command: string; args: string[] }
}

export function checkAgents(agents: Readonly<Record<string, AgentSpec>>) {
  const kinds = new Map<AgentKind, string>()
  for (const [name, spec] of Object.entries(agents)) {
    const other = kinds.get(spec.kind)
    if (other !== undefined)
      throw new Error(
        `agents ${other} and ${name} are both ${spec.kind}: the gateway runs one runtime per agent kind`,
      )
    kinds.set(spec.kind, name)
  }
}

export async function agentLaunches(
  agents: Readonly<Record<string, AgentSpec>>,
  root: string,
): Promise<readonly AgentLaunch[]> {
  const entries = Object.entries(agents)
  if (entries.length === 0) return []
  const mock = (await import("@nessalabs/mock-agents")) as unknown as MockAgents
  return entries.map(([name, spec]) => {
    const control = join(root, "agents", name)
    mkdirSync(control, { recursive: true })
    const launched = mock.mockAgent(spec.kind, { control, assumeSignedIn: true })
    const staged = STAGED_ENTRY.has(spec.kind)
    return {
      name,
      kind: spec.kind,
      control,
      command: launched.command,
      stagedRuntime: staged ? launched.args.slice(0, 1) : [],
      args: staged ? launched.args.slice(1) : launched.args,
      model: AGENT_MODELS[spec.kind],
    }
  })
}

function lines(path: string): unknown[] {
  if (!existsSync(path)) return []
  return readFileSync(path, "utf8")
    .split("\n")
    .filter((line) => line.trim() !== "")
    .flatMap((line) => {
      try {
        return [JSON.parse(line) as unknown]
      } catch {
        return []
      }
    })
}

function field(value: unknown, name: string): unknown {
  return typeof value === "object" && value !== null && Object.hasOwn(value, name)
    ? (value as Record<string, unknown>)[name]
    : undefined
}

function writeWhole(path: string, value: unknown) {
  writeFileSync(`${path}.part`, `${JSON.stringify(value)}\n`)
  renameSync(`${path}.part`, path)
}

export function agentHandle(
  launch: AgentLaunch,
  present: (capability: "agent.adversarial") => boolean,
): AgentHandle {
  const at = (file: string) => join(launch.control, file)
  return {
    name: launch.name,
    kind: launch.kind,
    async queueTurn(turn) {
      const steps = field(turn, "steps")
      if (!Array.isArray(steps))
        throw new Error(`a queued turn for ${launch.name} is { steps: [...] }`)
      if (existsSync(at(CONTROL.nextTurn)))
        throw new Error(
          `${launch.name} has not played the turn queued before: send a prompt before queueing another`,
        )
      writeWhole(at(CONTROL.nextTurn), turn)
    },
    async holdTool() {
      throw new NotReachedError(["agent.hold"])
    },
    async releaseTool() {
      throw new NotReachedError(["agent.hold"])
    },
    async calls(): Promise<readonly ModelCall[]> {
      return lines(at(CONTROL.calls)).map((line) => ({
        seq: Number(field(line, "seq")),
        path: String(field(line, "path")),
        credentialKind: String(field(line, "credential")),
        status: Number(field(line, "status")),
      }))
    },
    async frames(): Promise<readonly AgentFrame[]> {
      return lines(at(CONTROL.frames)).map((line) => ({
        seq: Number(field(line, "seq")),
        direction: field(line, "direction") === "sent" ? "sent" : "received",
        frame: field(line, "frame"),
      }))
    },
    async adversarial(behaviour: AdversarialBehaviour) {
      if (!present("agent.adversarial")) throw new NotReachedError(["agent.adversarial"])
      writeWhole(at(CONTROL.faults), { adversarial: behaviour })
    },
  }
}

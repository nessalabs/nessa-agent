import {
  existsSync,
  linkSync,
  mkdirSync,
  readFileSync,
  renameSync,
  rmSync,
  writeFileSync,
} from "node:fs"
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
import { NotReachedError, UndeclaredError } from "./api.ts"

export const AGENT_HANDLES = true

export const AGENT_MODELS: Readonly<Record<AgentKind, string>> = {
  claude: "claude-sonnet-5",
  codex: "gpt-6-astra",
  opencode: "opencode/nemotron-3.5-lightning-free",
  kiro: "kiro_planner",
}

export const REAL_CLI_BINARIES: Readonly<Partial<Record<AgentKind, string>>> = {
  claude: "crates/nessa-sdk/harnesses/claude-acp/node_modules/.bin/claude-agent-acp",
  codex: "crates/nessa-sdk/harnesses/codex-acp/node_modules/.bin/codex-acp",
}

const STAGED_ENTRY: ReadonlySet<AgentKind> = new Set(["claude", "codex"])

type MockAgents = typeof import("@nessalabs/mock-agents")

const NAME = /^[a-z][a-z0-9-]{0,31}$/

async function mockAgents(): Promise<MockAgents> {
  return import("@nessalabs/mock-agents")
}

export function checkAgents(agents: Readonly<Record<string, AgentSpec>>) {
  const kinds = new Map<AgentKind, string>()
  for (const [name, spec] of Object.entries(agents)) {
    if (!NAME.test(name))
      throw new Error(
        `an agent's name is lowercase letters, digits and dashes: ${JSON.stringify(name)}`,
      )
    if (!Object.hasOwn(AGENT_MODELS, spec.kind))
      throw new Error(`${name} has no agent kind ${JSON.stringify(spec.kind)}`)
    if (spec.realCli === true && !Object.hasOwn(REAL_CLI_BINARIES, spec.kind))
      throw new Error(
        `${name} has no pinned real CLI for agent kind ${JSON.stringify(spec.kind)}`,
      )
    const other = kinds.get(spec.kind)
    if (other !== undefined)
      throw new Error(
        `agents ${other} and ${name} are both ${spec.kind}: the gateway runs one runtime per agent kind`,
      )
    kinds.set(spec.kind, name)
  }
}

export const NO_MODEL = "http://127.0.0.1:9"

export function pointClaudeAt(
  directory: string,
  modelUrl: string,
  env: Readonly<Record<string, string>> = {},
): void {
  const account = join(directory, "home", ".claude")
  mkdirSync(account, { recursive: true })
  writeFileSync(
    join(account, "settings.json"),
    JSON.stringify({ env: { ...env, ANTHROPIC_BASE_URL: modelUrl } }),
  )
}

export async function agentLaunches(
  agents: Readonly<Record<string, AgentSpec>>,
  root: string,
  repositoryRoot: string = "",
): Promise<readonly AgentLaunch[]> {
  const entries = Object.entries(agents)
  if (entries.length === 0) return []
  const needsMock = entries.some(([, spec]) => spec.realCli !== true)
  const mock = needsMock ? await mockAgents() : undefined
  return entries.map(([name, spec]) => {
    const control = join(root, "agents", name)
    mkdirSync(control, { recursive: true })
    if (spec.realCli === true) {
      const relative = Object.hasOwn(REAL_CLI_BINARIES, spec.kind)
        ? REAL_CLI_BINARIES[spec.kind]
        : undefined
      if (relative === undefined)
        throw new Error(`no pinned real CLI binary for ${spec.kind}`)
      const command = join(repositoryRoot, relative)
      if (!existsSync(command))
        throw new Error(`pinned real CLI binary not found at ${command}`)
      return {
        name,
        kind: spec.kind,
        control,
        command,
        stagedRuntime: [],
        args: [],
        model: AGENT_MODELS[spec.kind],
        realCli: true,
      }
    }
    const launched = (mock as MockAgents).mockAgent(spec.kind, {
      control,
      assumeSignedIn: true,
    })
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

export async function agentHandle(
  launch: AgentLaunch,
  declared: (capability: "agent.adversarial" | "agent.hold") => boolean,
): Promise<AgentHandle> {
  if (launch.realCli === true) {
    const unsupported = (method: string) => async (): Promise<never> => {
      throw new Error(
        `${launch.name} is a real CLI agent and does not support mock control method ${method}()`,
      )
    }
    return {
      name: launch.name,
      kind: launch.kind,
      queueTurn: unsupported("queueTurn"),
      holdTool: unsupported("holdTool"),
      releaseTool: unsupported("releaseTool"),
      calls: unsupported("calls"),
      frames: unsupported("frames"),
      adversarial: unsupported("adversarial"),
    }
  }
  const { ControlFile } = await mockAgents()
  const at = (file: string) => join(launch.control, file)
  const undeclared = (capability: "agent.adversarial" | "agent.hold"): never => {
    throw new UndeclaredError(capability)
  }
  return {
    name: launch.name,
    kind: launch.kind,
    async queueTurn(turn) {
      const steps = field(turn, "steps")
      if (!Array.isArray(steps))
        throw new Error(`a queued turn for ${launch.name} is { steps: [...] }`)
      const part = `${at(ControlFile.NextTurn)}.${process.pid}.part`
      writeFileSync(part, `${JSON.stringify(turn)}\n`)
      try {
        linkSync(part, at(ControlFile.NextTurn))
      } catch (error) {
        if (field(error, "code") === "EEXIST")
          throw new Error(
            `${launch.name} has not played the turn queued before: send a prompt before queueing another`,
            { cause: error },
          )
        throw error
      } finally {
        rmSync(part, { force: true })
      }
    },
    async holdTool() {
      if (!declared("agent.hold")) undeclared("agent.hold")
      throw new NotReachedError(["agent.hold"])
    },
    async releaseTool() {
      if (!declared("agent.hold")) undeclared("agent.hold")
      throw new NotReachedError(["agent.hold"])
    },
    async calls(): Promise<readonly ModelCall[]> {
      return lines(at(ControlFile.Calls)).map((line) => ({
        seq: Number(field(line, "seq")),
        process: Number(field(line, "process")),
        path: String(field(line, "path")),
        credentialKind: String(field(line, "credential")),
        status: Number(field(line, "status")),
        purpose: String(field(line, "purpose")),
      }))
    },
    async frames(): Promise<readonly AgentFrame[]> {
      return lines(at(ControlFile.Frames)).map((line) => ({
        seq: Number(field(line, "seq")),
        direction: field(line, "direction") === "sent" ? "sent" : "received",
        frame: field(line, "frame"),
      }))
    },
    async adversarial(behaviour: AdversarialBehaviour) {
      if (!declared("agent.adversarial")) undeclared("agent.adversarial")
      if (behaviour.detail !== undefined && Object.keys(behaviour.detail).length > 0)
        throw new Error(
          "mock-agents takes an adversarial behaviour by name only: drop its detail",
        )
      const path = at(ControlFile.Faults)
      const existing: unknown = existsSync(path)
        ? JSON.parse(readFileSync(path, "utf8"))
        : {}
      const faults = typeof existing === "object" && existing !== null ? existing : {}
      const adversarial = field(faults, "adversarial")
      writeWhole(path, {
        ...faults,
        adversarial: {
          ...(typeof adversarial === "object" && adversarial !== null ? adversarial : {}),
          [behaviour.kind]: true,
        },
      })
    },
  }
}

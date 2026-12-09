import type {
  AgentKind,
  AgentSpec,
  ClockSpec,
  Jitter,
  PersonRole,
  PersonSpec,
} from "./api.ts"

export function person(options: { readonly role?: PersonRole } = {}): PersonSpec {
  return { role: options.role ?? "member" }
}

const agent =
  (kind: AgentKind) =>
  (options: { readonly native?: boolean } = {}): AgentSpec => ({
    kind,
    native: options.native ?? false,
  })

export const mock = {
  claude: agent("claude"),
  codex: agent("codex"),
  opencode: agent("opencode"),
  kiro: agent("kiro"),
}

export const realCli = {
  claude: (): AgentSpec => ({ kind: "claude", native: false, realCli: true }),
  codex: (): AgentSpec => ({ kind: "codex", native: false, realCli: true }),
}

export const clock = {
  real: (): ClockSpec => ({ kind: "real" }),
  sim: (options: {
    readonly reaches: "gateway" | "gateway+agents" | "gateway+agents+window"
    readonly jitter?: Jitter
  }): ClockSpec => ({
    kind: "sim",
    reaches: options.reaches,
    ...(options.jitter ? { jitter: options.jitter } : {}),
  }),
}

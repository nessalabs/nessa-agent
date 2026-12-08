import type { AgentKind, AgentSpec, ClockSpec, Jitter, PersonSpec } from "./api.ts"

export function person(options: { readonly admin?: boolean } = {}): PersonSpec {
  return { admin: options.admin ?? false }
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

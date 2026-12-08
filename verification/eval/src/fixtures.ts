import type { AgentKind, AgentSpec, ClockSpec, PersonRole, PersonSpec } from "./api.ts"

export function person(
  options: { readonly admin?: boolean; readonly role?: PersonRole } = {},
): PersonSpec {
  const role = options.role ?? (options.admin ? "admin" : "member")
  return { admin: role !== "member", role }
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
  }): ClockSpec => ({
    kind: "sim",
    reaches: options.reaches,
  }),
}

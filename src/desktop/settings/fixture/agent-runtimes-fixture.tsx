import { useMemo, useState, type ReactNode } from "react"
import type { AgentRuntimeStatus } from "@nessa/client"
import {
  AgentRuntimesContext,
  type AgentRuntimesHost,
  type AgentRuntimesSource,
} from "../ui/agent-runtimes-tab"

const names = {
  claude: "Claude Code",
  codex: "Codex",
  opencode: "OpenCode",
  kiro: "Kiro",
  antigravity: "Antigravity",
}

const base = (agent: string, rest: Partial<AgentRuntimeStatus>): AgentRuntimeStatus => ({
  agent,
  state: "ready",
  provisional: false,
  pinned: false,
  generation: 4,
  ...rest,
})

const file = "/Users/sam/.claude/settings.json"

const claudeStates: Record<string, Partial<AgentRuntimeStatus>> = {
  resolving: { state: "resolving" },
  provisional: {
    state: "ready",
    provisional: true,
    version: "2.1.4",
    path: "/Users/sam/.local/bin/claude",
  },
  ready: { state: "ready", version: "2.1.4", path: "/Users/sam/.local/bin/claude" },
  missing: {
    state: "missing",
    installCommand: "curl -fsSL https://claude.ai/install.sh | bash",
  },
  unresolved: { state: "unresolved" },
  outdated: {
    state: "outdated",
    version: "2.0.3",
    required: "2.1.0",
    path: "/usr/local/bin/claude",
    updateCommand: "claude update",
  },
  blocked: {
    state: "blocked",
    version: "2.0.9",
    path: "/usr/local/bin/claude",
    updateCommand: "claude update",
  },
  shadowed: {
    state: "shadowed",
    version: "2.0.3",
    required: "2.1.0",
    path: "/usr/local/bin/claude",
    newerPath: "/Users/sam/.local/bin/claude",
    updateCommand: "claude update",
  },
  invalid: {
    state: "invalid",
    pinned: true,
    path: "/Users/sam/.asdf/shims/claude",
    invalidReason: "unsupported_shim",
  },
  pinned: {
    state: "ready",
    pinned: true,
    version: "2.1.4",
    path: "/opt/tools/claude/bin/claude",
  },
  managed: { state: "managed", version: "2.1.4", path: "/usr/local/bin/claude" },
  "note-model": {
    state: "ready",
    version: "2.1.4",
    path: "/Users/sam/.local/bin/claude",
    notes: [{ kind: "anthropic_model_in_settings", names: ["ANTHROPIC_MODEL"], file }],
  },
  "note-credentials": {
    state: "ready",
    version: "2.1.4",
    path: "/Users/sam/.local/bin/claude",
    notes: [
      {
        kind: "provider_credentials_in_shell",
        names: ["AWS_ACCESS_KEY_ID", "AWS_SECRET_ACCESS_KEY", "AWS_SESSION_TOKEN"],
        file,
      },
    ],
  },
  notes: {
    state: "ready",
    version: "2.1.4",
    path: "/Users/sam/.local/bin/claude",
    notes: [
      { kind: "anthropic_model_in_settings", names: ["ANTHROPIC_MODEL"], file },
      {
        kind: "provider_credentials_in_shell",
        names: ["AWS_ACCESS_KEY_ID", "AWS_SECRET_ACCESS_KEY"],
        file,
      },
    ],
  },
}

const others: readonly AgentRuntimeStatus[] = [
  base("codex", { version: "0.98.0", path: "/opt/homebrew/bin/codex" }),
  base("opencode", {
    state: "missing",
    installCommand: "curl -fsSL https://opencode.ai/install | bash",
  }),
  base("kiro", {
    state: "shadowed",
    version: "1.20.0",
    path: "/usr/local/bin/kiro-cli",
    newerPath: "/Users/sam/.local/bin/kiro-cli",
    updateCommand: "kiro-cli update",
  }),
  base("antigravity", { state: "resolving" }),
]

export function agentRuntimesFixtureStatuses(claude: string): AgentRuntimeStatus[] {
  const chosen = Object.hasOwn(claudeStates, claude)
    ? claudeStates[claude]
    : claudeStates.outdated
  return [base("claude", chosen ?? {}), ...others]
}

export function AgentRuntimesFixture({
  claude,
  host,
  listed = true,
  children,
}: {
  claude: string
  listed?: boolean
  host: AgentRuntimesHost
  children: ReactNode
}) {
  const [agents, setAgents] = useState(() => agentRuntimesFixtureStatuses(claude))
  const [checking, setChecking] = useState<ReadonlySet<string>>(new Set())
  const source = useMemo<AgentRuntimesSource>(() => {
    const settle = (ids: readonly string[]) => {
      setChecking(new Set(ids))
      setTimeout(() => setChecking(new Set()), 1100)
    }
    const replace = (agent: string, next: Partial<AgentRuntimeStatus>) =>
      setAgents((all) =>
        all.map((each) =>
          each.agent === agent
            ? { ...each, ...next, generation: each.generation + 1 }
            : each,
        ),
      )
    return {
      host,
      names,
      listed,
      agents: listed ? agents : [],
      isChecking: (agent) => checking.has(agent),
      recheck: async (agent) => {
        settle(agent ? [agent] : agents.map((each) => each.agent))
        return undefined
      },
      choosePath: async (agent, path) => {
        await new Promise((resolve) => setTimeout(resolve, 500))
        if (path === null) {
          replace(agent, { pinned: false })
          return undefined
        }
        if (path.includes("tmp")) return { kind: "invalid", reason: "temporary_folder" }
        if (!path.startsWith("/")) return { kind: "not-a-path" }
        replace(agent, {
          state: "ready",
          pinned: true,
          version: "2.1.4",
          path,
          newerPath: undefined,
          invalidReason: undefined,
          required: undefined,
        })
        return undefined
      },
      ...(host.kind === "local" && {
        pickFile: async () => "/opt/tools/claude/bin/claude",
      }),
    }
  }, [agents, checking, host, listed])
  return (
    <AgentRuntimesContext.Provider value={source}>
      {children}
    </AgentRuntimesContext.Provider>
  )
}

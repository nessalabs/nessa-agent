import { useMemo, useState, type ReactNode } from "react"
import type { AgentRuntimeStatus } from "@nessa/client/internal"
import type { CatalogLaunch } from "../model/catalog-enable"
import {
  AgentRuntimesContext,
  canUpdate,
  type AgentRuntimesHost,
  type AgentRuntimesSource,
} from "../ui/agent-runtimes-context"

const names = {
  claude: "Claude Code",
  codex: "Codex",
  opencode: "OpenCode",
  kiro: "Kiro",
  antigravity: "Antigravity",
  quokka: "Quokka",
}

const quokkaLaunch = (catalog: string): CatalogLaunch => ({
  agent: "quokka",
  program: "quokka",
  arguments: ["acp"],
  launchDigest: "a".repeat(64),
  enabled: catalog === "enabled" || catalog === "turning-off",
})

const quokkaFound = (catalog: string): AgentRuntimeStatus | undefined =>
  catalog === "missing"
    ? base("quokka", {
        state: "missing",
        installCommand: "npm install -g quokka-cli",
      })
    : base("quokka", { version: "1.4.0", path: "/Users/sam/.local/bin/quokka" })

const base = (agent: string, rest: Partial<AgentRuntimeStatus>): AgentRuntimeStatus => ({
  agent,
  state: "ready",
  provisional: false,
  pinned: false,
  generation: 4,
  ...rest,
})

const claudeStates: Record<string, Partial<AgentRuntimeStatus>> = {
  resolving: { state: "resolving" },
  provisional: {
    state: "ready",
    provisional: true,
    version: "2.1.4",
    path: "/Users/sam/.local/bin/claude",
  },
  ready: {
    state: "ready",
    version: "2.1.4",
    path: "/Users/sam/.local/bin/claude",
    updateCommand: "claude update",
    update: "possible",
  },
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
    update: "possible",
  },
  updating: {
    state: "outdated",
    version: "2.0.3",
    required: "2.1.0",
    path: "/usr/local/bin/claude",
    updateCommand: "claude update",
    update: "running",
  },
  "update-failed": {
    state: "outdated",
    version: "2.0.3",
    required: "2.1.0",
    path: "/usr/local/bin/claude",
    updateCommand: "claude update",
    update: "possible",
    updateTrouble: "not_enough",
  },
  "too-new": {
    state: "blocked",
    version: "3.0.0",
    required: "2.1.0",
    path: "/usr/local/bin/claude",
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
    notes: [{ kind: "anthropic_model_in_settings", names: ["ANTHROPIC_MODEL"] }],
  },
  "note-credentials": {
    state: "ready",
    version: "2.1.4",
    path: "/Users/sam/.local/bin/claude",
    notes: [
      {
        kind: "provider_credentials_in_shell",
        names: ["AWS_ACCESS_KEY_ID", "AWS_SECRET_ACCESS_KEY", "AWS_SESSION_TOKEN"],
      },
    ],
  },
  notes: {
    state: "ready",
    version: "2.1.4",
    path: "/Users/sam/.local/bin/claude",
    notes: [
      { kind: "anthropic_model_in_settings", names: ["ANTHROPIC_MODEL"] },
      {
        kind: "provider_credentials_in_shell",
        names: ["AWS_ACCESS_KEY_ID", "AWS_SECRET_ACCESS_KEY"],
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
  catalog,
  children,
}: {
  claude: string
  catalog?: string | null
  listed?: boolean
  host: AgentRuntimesHost
  children: ReactNode
}) {
  const [agents, setAgents] = useState(() => {
    const found = catalog ? quokkaFound(catalog) : undefined
    return [...agentRuntimesFixtureStatuses(claude), ...(found ? [found] : [])]
  })
  const [launches, setLaunches] = useState<CatalogLaunch[]>(() =>
    catalog ? [quokkaLaunch(catalog)] : [],
  )
  const [moved, setMoved] = useState(catalog === "changed")
  const [checking, setChecking] = useState<ReadonlySet<string>>(new Set())
  const [updating, setUpdating] = useState<ReadonlySet<string>>(new Set())
  const [enabling, setEnabling] = useState<ReadonlySet<string>>(new Set())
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
      isUpdating: (agent) =>
        updating.has(agent) ||
        agents.some((each) => each.agent === agent && each.update === "running"),
      update: async (agent) => {
        const ids = agents
          .filter((each) => (agent ? each.agent === agent : canUpdate(each)))
          .map((each) => each.agent)
        setUpdating(new Set(ids))
        setTimeout(() => {
          setUpdating(new Set())
          for (const id of ids) replace(id, { state: "ready", version: "2.1.4" })
        }, 1600)
        return undefined
      },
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
      ...(catalog && {
        catalog: launches,
        isEnabling: (agent) => enabling.has(agent),
        setEnabled: async (agent, enabled, launchDigest) => {
          setEnabling((now) => new Set([...now, agent]))
          if (catalog === "turning-off") await new Promise(() => undefined)
          await new Promise((resolve) => setTimeout(resolve, 700))
          setEnabling((now) => new Set([...now].filter((each) => each !== agent)))
          if (catalog === "member") return { kind: "not_allowed" }
          if (moved) {
            setMoved(false)
            setLaunches((all) =>
              all.map((each) =>
                each.agent === agent
                  ? {
                      ...each,
                      arguments: ["acp", "--stdio"],
                      launchDigest: "b".repeat(64),
                    }
                  : each,
              ),
            )
            return { kind: "launch-changed" }
          }
          setLaunches((all) =>
            all.map((each) =>
              each.agent === agent && each.launchDigest === launchDigest
                ? { ...each, enabled }
                : each,
            ),
          )
          return undefined
        },
      }),
      ...(host.kind === "local" && {
        pickFile: async () => "/opt/tools/claude/bin/claude",
      }),
    }
  }, [agents, checking, updating, enabling, host, listed, catalog, launches, moved])
  return (
    <AgentRuntimesContext.Provider value={source}>
      {children}
    </AgentRuntimesContext.Provider>
  )
}

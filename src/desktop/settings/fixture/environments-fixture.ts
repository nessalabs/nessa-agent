import type { ReplyStyles, WorktreeSettings } from "@nessa/client/internal"
import type { Worktree, WorktreeContents } from "../model/worktree-list"
import type { RepositorySetup } from "../model/worktree-setups"
import {
  createAgentDescriptions,
  windowAgents,
  type AgentDescriptions,
} from "../../../onboarding/model/onboarding"
import type { ActiveWorkspacePort, GatewayRegistryPort } from "../../workspace"
import {
  createActiveWorkspaceController,
  memoryActiveWorkspaceStore,
} from "../../workspace"
import {
  environmentChatSettings,
  registryEnvironments,
} from "../adapters/environment-settings-gateway"
import type {
  DecisionSettingsGateway,
  EasyChoiceSettings,
} from "../adapters/decision-settings-gateway"
import {
  inMemoryEnvironmentSettings,
  type InMemoryEnvironmentSettings,
} from "../adapters/in-memory-environment-settings"
import { sampleTools } from "../../tools/adapters/sample-tools"
import type { ToolsSource } from "../../tools/application/ports"
import { toolChoices, type ToolChoices } from "../../tools/application/tool-choices"
import type { EnvironmentList } from "../application/environment-settings"
import type {
  SettingsEnvironments,
  WorkspaceSettingsGateways,
} from "../ui/environments-provider"

export interface EnvironmentsFixture {
  readonly registry: GatewayRegistryPort
  readonly workspace: ActiveWorkspacePort
  readonly source: SettingsEnvironments
  readonly tools: ToolChoices
  readonly toolsOf: Readonly<Record<string, ToolsSource>>
  readonly decisions: InMemoryEnvironmentSettings<EasyChoiceSettings>
  descriptionsOf(id: string): AgentDescriptions
  setOnline(id: string, online: boolean): void
}

const updatedAtMs = 1_700_000_000_000

const easy = (easyChoices: EasyChoiceSettings["easyChoices"]): EasyChoiceSettings => ({
  easyChoices,
  easyAfterSeconds: 300,
  screen: true,
  rev: 1,
})

export function soleEnvironment(
  decisionSettings: DecisionSettingsGateway,
): SettingsEnvironments {
  const environments: EnvironmentList = {
    list: () => [{ id: "local", name: "This Mac", online: true }],
    subscribe: () => () => {},
  }
  const gatewaysOf = () => ({ decisionSettings }) as WorkspaceSettingsGateways
  return {
    environments,
    descriptionsOf: () => windowAgents,
    gatewaysOf,
    chat: environmentChatSettings(environments, gatewaysOf),
  }
}

export function environmentsFixture(
  gateways: (id: string) => Partial<WorkspaceSettingsGateways> = () => ({}),
  teams: "none" | "one" | "several" = "one",
): EnvironmentsFixture {
  const listeners = new Set<Parameters<GatewayRegistryPort["subscribe"]>[0]>()
  let listed: ReturnType<GatewayRegistryPort["list"]> = [
    {
      gatewayId: "local",
      label: "This Mac",
      url: "ws://127.0.0.1:4200",
      status: "connected",
      isLocal: true,
      updatedAtMs,
    },
    {
      gatewayId: "box",
      label: "Cloud box",
      url: "wss://box.example.com",
      status: "connected",
      isLocal: false,
      updatedAtMs,
    },
    {
      gatewayId: "org:acme",
      label: "Acme",
      isOrganization: true,
      url: "wss://acme.example.com",
      status: "reconnecting",
      isLocal: false,
      updatedAtMs,
    },
    {
      gatewayId: "org:orbit",
      label: "Orbit",
      isOrganization: true,
      url: "wss://orbit.example.com",
      status: "connected",
      isLocal: false,
      updatedAtMs,
    },
  ]
  const kept: readonly string[] = {
    none: [],
    one: ["org:acme"],
    several: ["org:acme", "org:orbit"],
  }[teams]
  listed = listed.filter(
    ({ gatewayId }) => !gatewayId.startsWith("org:") || kept.includes(gatewayId),
  )
  const registry: GatewayRegistryPort = {
    list: () => listed,
    organizations: () => listed.filter((each) => each.gatewayId.startsWith("org:")),
    subscribe(listener) {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
    add: async () => listed[0],
    remove: async () => {},
    rename: () => {},
    reconnect: () => {},
    dispose: () => {},
  }
  const decisions = inMemoryEnvironmentSettings<EasyChoiceSettings>({
    local: easy("wait"),
    box: easy("you"),
    "org:acme": easy("wait"),
  })
  const replies = inMemoryEnvironmentSettings<ReplyStyles["nessa"]>({
    local: {},
    box: { session: { mode: "custom", text: "Keep it short." } },
    "org:acme": {},
  })
  const styles = (nessa: ReplyStyles["nessa"]): ReplyStyles => ({
    nessa,
    effective: {
      coordinator: nessa.coordinator ?? { mode: "plain" },
      session: nessa.session ?? { mode: "plain" },
    },
  })
  const worktrees = inMemoryEnvironmentSettings<WorktreeSettings>({
    local: { shareDiskSpace: true, clearOldWorktrees: true },
    box: { shareDiskSpace: true, clearOldWorktrees: true },
  })
  const setups = new Map<string, readonly RepositorySetup[]>([
    [
      "local",
      [
        {
          folder: "/Users/sam/code/desktop-app",
          commands: ["pnpm install --frozen-lockfile"],
          isOn: true,
        },
        {
          folder: "/Users/sam/code/home-lab",
          commands: ["uv sync --frozen", "make database"],
          isOn: false,
        },
      ],
    ],
    ["box", [{ folder: "/home/sam/gateway", commands: ["npm ci"], isOn: true }]],
  ])
  const worktree = (
    chat: string,
    project: string,
    stands: Worktree["stands"],
  ): Worktree => ({
    sessionId: chat,
    project: `/Users/sam/code/${project}`,
    branch: `nessa/${project}-${chat}`,
    folder: `/Users/sam/.nessa/own-copies/folders/${chat}`,
    stands,
    ...(stands === "removed" ? { removedAtMs: Date.UTC(2026, 11, 28, 12) } : {}),
    ...(stands === "kept" ? { goesAtMs: Date.UTC(2100, 0, 7, 12) } : {}),
  })
  const worktreesOf = new Map<string, readonly Worktree[]>([
    [
      "local",
      [
        worktree("one", "desktop-app", "used"),
        worktree("two", "desktop-app", "used"),
        worktree("three", "home-lab", "used"),
        worktree("four", "desktop-app", "kept"),
        worktree("five", "home-lab", "kept"),
        worktree("six", "desktop-app", "removed"),
      ],
    ],
  ])
  const contentsOf: Record<string, WorktreeContents> = {
    one: { freesBytes: 1_900_000_000 },
    two: { freesBytes: 740_000_000 },
    three: { freesBytes: 96_000_000 },
    four: { freesBytes: 1_300_000_000 },
    five: { freesBytes: 410_000_000, heldBy: "other_repository" },
    six: { freesBytes: 12_000_000 },
  }
  const stand = (id: string, chat: string, stands: Worktree["stands"]) => {
    const now = worktreesOf.get(id) ?? []
    worktreesOf.set(
      id,
      now.map((each) =>
        each.sessionId === chat
          ? { ...each, stands, removedAtMs: Date.UTC(2026, 11, 30, 12) }
          : each,
      ),
    )
  }
  const made = new Map<string, WorkspaceSettingsGateways>()
  const gatewaysOf = (id: string): WorkspaceSettingsGateways => {
    const held = made.get(id)
    if (held) return held
    const next = {
      decisionSettings: {
        read: () => decisions.read(id),
        set: (settings: EasyChoiceSettings) => decisions.change(id, settings),
      },
      replyStyle: {
        read: async () => styles(await replies.read(id)),
        set: async (role, choice) => styles(await replies.change(id, { [role]: choice })),
      },
      worktreeSettings: {
        read: () => worktrees.read(id),
        set: (settings) => worktrees.change(id, settings),
        setups: async () => ({ setups: setups.get(id) ?? [], areMore: false }),
        setSetup: async (setup) => {
          const kept = setups.get(id) ?? []
          setups.set(
            id,
            kept.map((each) => (each.folder === setup.folder ? setup : each)),
          )
        },
        worktrees: async () => {
          const isClearing = worktrees.kept(id)?.clearOldWorktrees
          const all = (worktreesOf.get(id) ?? []).map(({ goesAtMs, ...each }) =>
            isClearing && goesAtMs !== undefined ? { ...each, goesAtMs } : each,
          )
          return { all, areMore: false }
        },
        contents: async (chat) => contentsOf[chat] ?? {},
        async remove(chat) {
          stand(id, chat, "removed")
          return "done"
        },
        async restore(chat) {
          stand(id, chat, "kept")
          return "done"
        },
      },
      ...gateways(id),
    } as WorkspaceSettingsGateways
    made.set(id, next)
    return next
  }
  const environments = registryEnvironments(registry)
  const toolsOf: Readonly<Record<string, ToolsSource>> = {
    local: sampleTools(),
    box: sampleTools({}, { database: "off" }),
    "org:acme": sampleTools(),
    "org:orbit": sampleTools(),
  }
  const toolsAt = (id: string) => toolsOf[id] as ToolsSource
  const tools = toolChoices(
    {
      read: (place) => toolsAt(place.gatewayId).read(place),
      choose: (place, tool, way) => toolsAt(place.gatewayId).choose(place, tool, way),
      letSuggest: (id, on) => toolsAt(id).letSuggest(id, on),
      answer: (place, answer) => toolsAt(place.gatewayId).answer(place, answer),
    },
    () => () => {},
  )
  const agents = new Map<string, AgentDescriptions>([["local", windowAgents]])
  const descriptionsOf = (id: string): AgentDescriptions => {
    const held = agents.get(id) ?? createAgentDescriptions()
    agents.set(id, held)
    return held
  }
  return {
    registry,
    workspace: createActiveWorkspaceController({
      registry: { ...registry, organizations: () => registry.organizations?.() ?? [] },
      store: memoryActiveWorkspaceStore({ activeWorkspaceId: "local" }),
    }),
    decisions,
    tools,
    toolsOf,
    descriptionsOf,
    source: {
      descriptionsOf,
      environments,
      gatewaysOf,
      chat: environmentChatSettings(environments, gatewaysOf, tools),
    },
    setOnline(id, online) {
      listed = listed.map((each) =>
        each.gatewayId === id
          ? { ...each, status: online ? "connected" : "reconnecting" }
          : each,
      )
      for (const listener of listeners) listener(listed)
    },
  }
}

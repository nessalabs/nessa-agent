import type { DecisionSettings, ReplyStyles } from "@nessa/client"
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
import {
  inMemoryEnvironmentSettings,
  type InMemoryEnvironmentSettings,
} from "../adapters/in-memory-environment-settings"
import type {
  SettingsEnvironments,
  WorkspaceSettingsGateways,
} from "../ui/environments-provider"

export interface EnvironmentsFixture {
  readonly registry: GatewayRegistryPort
  readonly workspace: ActiveWorkspacePort
  readonly source: SettingsEnvironments
  readonly decisions: InMemoryEnvironmentSettings<DecisionSettings>
  descriptionsOf(id: string): AgentDescriptions
  setOnline(id: string, online: boolean): void
}

const updatedAtMs = 1_700_000_000_000

export function environmentsFixture(
  gateways: (id: string) => Partial<WorkspaceSettingsGateways> = () => ({}),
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
      url: "wss://acme.example.com",
      status: "reconnecting",
      isLocal: false,
      updatedAtMs,
    },
  ]
  const registry: GatewayRegistryPort = {
    list: () => listed,
    organizations: () => listed.filter((each) => each.gatewayId === "org:acme"),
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
  const decisions = inMemoryEnvironmentSettings<DecisionSettings>({
    local: { autoPick: true, autoPickAfterSeconds: 300 },
    box: { autoPick: false, autoPickAfterSeconds: 300 },
    "org:acme": { autoPick: true, autoPickAfterSeconds: 300 },
  })
  const replies = inMemoryEnvironmentSettings<ReplyStyles["nessa"]>({
    local: {},
    box: { thread: { mode: "custom", text: "Keep it short." } },
    "org:acme": {},
  })
  const styles = (nessa: ReplyStyles["nessa"]): ReplyStyles => ({
    nessa,
    effective: {
      coordinator: nessa.coordinator ?? { mode: "plain" },
      thread: nessa.thread ?? { mode: "plain" },
    },
  })
  const made = new Map<string, WorkspaceSettingsGateways>()
  const gatewaysOf = (id: string): WorkspaceSettingsGateways => {
    const held = made.get(id)
    if (held) return held
    const next = {
      decisionSettings: {
        read: () => decisions.read(id),
        set: (settings: DecisionSettings) => decisions.change(id, settings),
      },
      replyStyle: {
        read: async () => styles(await replies.read(id)),
        set: async (role, choice) => styles(await replies.change(id, { [role]: choice })),
      },
      ...gateways(id),
    } as WorkspaceSettingsGateways
    made.set(id, next)
    return next
  }
  const environments = registryEnvironments(registry)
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
      store: memoryActiveWorkspaceStore({ activeWorkspaceId: "local", chosen: true }),
      initialChosen: true,
    }),
    decisions,
    descriptionsOf,
    source: {
      descriptionsOf,
      environments,
      gatewaysOf,
      chat: environmentChatSettings(environments, gatewaysOf),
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

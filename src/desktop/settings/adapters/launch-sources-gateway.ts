import {
  AgentLaunchSource,
  AgentStartedSource,
  type AgentsListResult,
  type ClientGroups,
  type ConnectionState,
} from "@nessa/client/internal"
import { agentChoices, type AgentId } from "../../../onboarding/model/onboarding"

export interface LaunchSourcesClient extends Pick<ClientGroups, "agents"> {
  onConnectionStateChange(handler: (state: ConnectionState) => void): () => void
}

export interface LaunchSourceRow {
  readonly agent: AgentId
  readonly name: string
  readonly stored: AgentLaunchSource
  readonly started?: AgentStartedSource
}

export type LaunchSourcesRead =
  | { readonly ok: true; readonly rows: readonly LaunchSourceRow[] }
  | { readonly ok: false }

export type LaunchSourceWrite =
  { readonly ok: true; readonly applied: boolean } | { readonly ok: false }

export type LaunchSourcesApply =
  { readonly ok: true; readonly restarting: boolean } | { readonly ok: false }

export interface LaunchSourcesGateway {
  read(): Promise<LaunchSourcesRead>
  set(
    agent: AgentId,
    source: AgentLaunchSource,
    requestId: string,
  ): Promise<LaunchSourceWrite>
  apply(requestId: string): Promise<LaunchSourcesApply>
  onReconnected(listener: () => void): () => void
}

export function runsMock(row: LaunchSourceRow): boolean {
  return row.started === AgentStartedSource.Mock
}

export function waitsForRestart(row: LaunchSourceRow): boolean {
  if (row.started === undefined) return false
  const startedMock = row.started !== AgentStartedSource.Default
  return startedMock !== (row.stored === AgentLaunchSource.Mock)
}

export function launchSourceRows(listed: AgentsListResult): readonly LaunchSourceRow[] {
  const names = new Map(agentChoices().map((choice) => [choice.id, choice.name]))
  const started = new Map(listed.items.map((agent) => [agent.agent, agent.launchSource]))
  return listed.launchSources.map((choice) => ({
    agent: choice.agent,
    name: names.get(choice.agent) ?? choice.agent,
    stored: choice.source,
    started: started.get(choice.agent),
  }))
}

export function launchSourcesGateway(options: {
  connected: () => Promise<LaunchSourcesClient>
}): LaunchSourcesGateway {
  const listeners = new Set<() => void>()
  let watched: LaunchSourcesClient | undefined
  let unwatch: (() => void) | undefined
  const watch = (client: LaunchSourcesClient) => {
    if (watched === client) return
    unwatch?.()
    watched = client
    unwatch = client.onConnectionStateChange((state) => {
      if (state.status !== "connected") return
      for (const listener of [...listeners]) listener()
    })
  }
  const agents = () =>
    options.connected().then((client) => {
      watch(client)
      return client.agents
    })
  return {
    onReconnected: (listener) => {
      const own = () => listener()
      listeners.add(own)
      return () => {
        listeners.delete(own)
      }
    },
    read: async () => {
      try {
        const listed = await agents().then((calls) => calls.list())
        return { ok: true, rows: launchSourceRows(listed) }
      } catch {
        return { ok: false }
      }
    },
    set: async (agent, source, requestId) => {
      try {
        const result = await agents().then((calls) =>
          calls.setLaunchSource({ agent, source }, { requestId }),
        )
        return { ok: true, applied: result.applied }
      } catch {
        return { ok: false }
      }
    },
    apply: async (requestId) => {
      try {
        const result = await agents().then((calls) =>
          calls.applyLaunchSources({}, { requestId }),
        )
        return { ok: true, restarting: result.restarting }
      } catch {
        return { ok: false }
      }
    },
  }
}

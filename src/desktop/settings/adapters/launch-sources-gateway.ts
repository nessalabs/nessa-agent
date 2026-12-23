/**
 * Launch sources, for Settings › Advanced › Mock agents: the window's client
 * (`client.agents`) read into one switch per agent. The stored choice is the
 * gateway's; the source each agent started from is what this run of the
 * gateway read at its start, so the two differ until Nessa restarts.
 */
import {
  AgentLaunchSource,
  AgentStartedSource,
  type AgentsApi,
  type ConnectionState,
} from "@nessa/client/internal"
import { agentChoices, type AgentId } from "../../../onboarding/model/onboarding"

/** What Settings asks of the window's gateway client. */
export interface LaunchSourcesClient {
  readonly agents: Pick<AgentsApi, "list" | "setLaunchSource" | "applyLaunchSources">
  onConnectionStateChange(handler: (state: ConnectionState) => void): () => void
}

/** One agent's stored choice beside what this run started from. `started`
 * is absent for an agent this gateway does not run. */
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
  /** Store one agent's choice. `requestId` names this attempt; a retry of
   * the same attempt passes the same id. */
  set(
    agent: AgentId,
    source: AgentLaunchSource,
    requestId: string,
  ): Promise<LaunchSourceWrite>
  /** Restart the gateway onto the stored choices, when one is owed. */
  apply(requestId: string): Promise<LaunchSourcesApply>
  /** Calls `listener` each time the connection a read, set or apply used
   * comes back, as it does after a restart, so the caller can read again.
   * Returns a function that stops it. */
  onReconnected(listener: () => void): () => void
}

/** Whether this agent's processes run the mock on this run. */
export function runsMock(row: LaunchSourceRow): boolean {
  return row.started === AgentStartedSource.Mock
}

/** Whether the stored choice waits for a restart to apply. */
export function waitsForRestart(row: LaunchSourceRow): boolean {
  if (row.started === undefined) return false
  const startedMock = row.started !== AgentStartedSource.Default
  return startedMock !== (row.stored === AgentLaunchSource.Mock)
}

/** The rows, in the gateway's order. `list()` has already checked the result
 * against the protocol, so this only reads it. */
export function launchSourceRows(
  listed: Awaited<ReturnType<AgentsApi["list"]>>,
): readonly LaunchSourceRow[] {
  const names = new Map(agentChoices().map((choice) => [choice.id, choice.name]))
  const started = new Map(listed.agents.map((agent) => [agent.agent, agent.launchSource]))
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
        const listed = await agents().then((api) => api.list())
        return { ok: true, rows: launchSourceRows(listed) }
      } catch {
        return { ok: false }
      }
    },
    set: async (agent, source, requestId) => {
      try {
        const result = await agents().then((api) =>
          api.setLaunchSource(agent, source, requestId),
        )
        return { ok: true, applied: result.applied }
      } catch {
        return { ok: false }
      }
    },
    apply: async (requestId) => {
      try {
        const result = await agents().then((api) => api.applyLaunchSources(requestId))
        return { ok: true, restarting: result.restarting }
      } catch {
        return { ok: false }
      }
    },
  }
}

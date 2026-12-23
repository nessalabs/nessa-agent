/**
 * Native-hook choices, for Settings › Native hooks: the window's client
 * (`client.agents`) read into one switch for each described agent whose own
 * hooks a person may allow.
 * Who may change the choice is the gateway's to say, by its answers.
 */
import type { AgentsApi, NativeHooksAgent } from "@nessa/client/internal"
import { agentChoices, type AgentId } from "../../../onboarding/model/onboarding"

/** What Settings asks of the window's gateway client. */
export interface NativeHooksClient {
  readonly agents: Pick<AgentsApi, "list" | "setNativeHooks">
}

/** The choice for one harness the caller can change. */
export type NativeHooksAgentName = AgentId

/** What the next process start of each such agent will do. True allows hooks. */
export type NativeHooksChoice = Readonly<Record<NativeHooksAgentName, boolean>>

/** A read, or the word that it could not be done. `unconfigured` names the
 * agents the catalog does not run here. */
export type NativeHooksRead =
  | {
      readonly ok: true
      readonly choice: NativeHooksChoice
      readonly unconfigured?: readonly NativeHooksAgentName[]
    }
  | { readonly ok: false }

/** The described agents whose own hooks a person may allow, in listing order. */
export function nativeHooksAgents(): readonly {
  readonly id: AgentId
  readonly name: string
}[] {
  return agentChoices().filter((choice) => choice.description.nativeHooks)
}

/** A change, or the word that it could not be done. */
export type NativeHooksWrite =
  | { readonly ok: true; readonly agent: NativeHooksAgentName; readonly enabled: boolean }
  | { readonly ok: false }

/** The two switches, as Settings › Native hooks manages them. */
export interface NativeHooksGateway {
  /** The stored choice. A missing catalog row does not change it. */
  read(): Promise<NativeHooksRead>
  /**
   * Change one harness. `requestId` names this attempt. A refusal leaves the
   * previous choice in effect.
   */
  set(
    agent: NativeHooksAgentName,
    enabled: boolean,
    requestId: string,
  ): Promise<NativeHooksWrite>
}

/**
 * The stored choice, and whether each harness is in the catalog. `list()`
 * has already checked the result against the protocol, so this only reads it.
 */
function selection(listed: Awaited<ReturnType<AgentsApi["list"]>>): NativeHooksRead {
  const names = new Set(listed.agents.map((agent) => agent.agent))
  const stored: Readonly<Record<string, string>> = { ...listed.nativeHooks }
  const agents = nativeHooksAgents().map((agent) => agent.id)
  return {
    ok: true,
    choice: Object.fromEntries(agents.map((agent) => [agent, stored[agent] === "on"])),
    unconfigured: agents.filter((agent) => !names.has(agent)),
  }
}

export function nativeHooksGateway(options: {
  connected: () => Promise<NativeHooksClient>
}): NativeHooksGateway {
  const agents = () => options.connected().then((client) => client.agents)
  return {
    read: async () => {
      try {
        const listed = await agents().then((api) => api.list())
        return selection(listed)
      } catch {
        return { ok: false }
      }
    },
    set: async (agent, enabled, requestId) => {
      try {
        const result = await agents().then((api) =>
          api.setNativeHooks(agent as NativeHooksAgent, enabled, requestId),
        )
        return { ok: true, agent: result.agent, enabled: result.enabled }
      } catch {
        return { ok: false }
      }
    },
  }
}

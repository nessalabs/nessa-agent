import type {
  AgentsListResult,
  ClientGroups,
  NativeHooksAgent,
} from "@nessa/client/internal"
import { agentChoices, type AgentId } from "../../../onboarding/model/onboarding"

export type NativeHooksCalls = Pick<ClientGroups, "agents">

export type NativeHooksAgentName = AgentId

export type NativeHooksChoice = Readonly<Record<NativeHooksAgentName, boolean>>

export type NativeHooksRead =
  | {
      readonly ok: true
      readonly choice: NativeHooksChoice
      readonly unconfigured?: readonly NativeHooksAgentName[]
    }
  | { readonly ok: false }

export function nativeHooksAgents(): readonly {
  readonly id: AgentId
  readonly name: string
}[] {
  return agentChoices().filter((choice) => choice.description.nativeHooks)
}

export type NativeHooksWrite =
  | { readonly ok: true; readonly agent: NativeHooksAgentName; readonly enabled: boolean }
  | { readonly ok: false }

export interface NativeHooksGateway {
  read(): Promise<NativeHooksRead>
  set(
    agent: NativeHooksAgentName,
    enabled: boolean,
    requestId: string,
  ): Promise<NativeHooksWrite>
}

function selection(listed: AgentsListResult): NativeHooksRead {
  const names = new Set(listed.items.map((agent) => agent.agent))
  const stored: Readonly<Record<string, string>> = { ...listed.nativeHooks }
  const agents = nativeHooksAgents().map((agent) => agent.id)
  return {
    ok: true,
    choice: Object.fromEntries(agents.map((agent) => [agent, stored[agent] === "on"])),
    unconfigured: agents.filter((agent) => !names.has(agent)),
  }
}

export function nativeHooksGateway(options: {
  connected: () => Promise<NativeHooksCalls>
}): NativeHooksGateway {
  const agents = () => options.connected().then((client) => client.agents)
  return {
    read: async () => {
      try {
        const listed = await agents().then((calls) => calls.list())
        return selection(listed)
      } catch {
        return { ok: false }
      }
    },
    set: async (agent, enabled, requestId) => {
      try {
        const result = await agents().then((calls) =>
          calls.setNativeHooks(
            { agent: agent as NativeHooksAgent, enabled },
            { requestId },
          ),
        )
        return { ok: true, agent: result.agent, enabled: result.enabled }
      } catch {
        return { ok: false }
      }
    },
  }
}

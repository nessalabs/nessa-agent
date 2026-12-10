import { useEffect, useMemo, useRef, useState, type ReactNode } from "react"
import { agentChoices } from "../../../onboarding/model/onboarding"
import {
  LOCAL_GATEWAY_ID,
  selectGatewayRuntimes,
  useWorkspaceSelector,
} from "../../workspace"
import type {
  AgentRuntimesGateway,
  PinAnswer,
  RecheckAnswer,
  RuntimeCommandProblem,
} from "../adapters/agent-runtimes-gateway"
import {
  answered,
  asked,
  isChecking,
  noChecks,
  unasked,
  settled,
  type RuntimeChecks,
} from "../model/runtime-checks"
import {
  AgentRuntimesContext,
  type AgentRuntimesHost,
  type AgentRuntimesSource,
} from "./agent-runtimes-tab"

export function useAgentRuntimesSource(options: {
  readonly gateway: AgentRuntimesGateway | undefined
  readonly host: AgentRuntimesHost
  readonly pickFile?: () => Promise<string | null>
  readonly newId: () => string
}): AgentRuntimesSource | undefined {
  const { gateway, host, pickFile, newId } = options
  const held = useWorkspaceSelector((state) =>
    selectGatewayRuntimes(state, LOCAL_GATEWAY_ID),
  )
  const [checks, setChecks] = useState<RuntimeChecks>(noChecks)
  const latest = useRef(held)
  const sending = useRef(new Set<string>())
  useEffect(() => {
    latest.current = held
    if (held) setChecks((now) => settled(now, held))
  }, [held])
  return useMemo(() => {
    if (!gateway) return undefined
    const names = Object.fromEntries(
      agentChoices().map((choice) => [choice.id, choice.name]),
    )
    const command = async <Answer extends RecheckAnswer | PinAnswer>(
      agents: readonly string[],
      send: () => Promise<Answer>,
      started: (answer: Extract<Answer, { ok: true }>) => {
        readonly gatewayEpoch: string
        readonly generations: readonly { agent: string; generation: number }[]
      },
    ): Promise<RuntimeCommandProblem | undefined> => {
      const asking = latest.current
      if (!asking) return { kind: "unanswered" }
      if (agents.some((agent) => sending.current.has(agent))) return { kind: "busy" }
      for (const agent of agents) sending.current.add(agent)
      setChecks((now) => asked(now, agents, asking))
      const answer = await send().finally(() => {
        for (const agent of agents) sending.current.delete(agent)
      })
      if (!answer.ok) {
        setChecks((now) => unasked(now, agents))
        return answer.problem
      }
      const begun = started(answer as Extract<Answer, { ok: true }>)
      const now = latest.current ?? asking
      setChecks((checks) =>
        unasked(answered(checks, begun.gatewayEpoch, begun.generations, now), agents),
      )
      return undefined
    }
    return {
      host,
      names,
      listed: held !== undefined,
      agents: held?.statuses ?? [],
      isChecking: (agent) => isChecking(checks, agent),
      recheck: async (agent) => {
        const agents = agent
          ? [agent]
          : (held?.statuses ?? []).map((status) => status.agent)
        return command(
          agents,
          () => gateway.recheck(agent, newId()),
          (ok) => ok,
        )
      },
      choosePath: async (agent, path) => {
        return command(
          [agent],
          () => gateway.setPath(agent, path, newId()),
          (ok) => ({
            gatewayEpoch: ok.gatewayEpoch,
            generations: [{ agent, generation: ok.status.generation }],
          }),
        )
      },
      ...(pickFile && { pickFile }),
    }
  }, [gateway, held, checks, host, pickFile, newId])
}

export function AgentRuntimesProvider({
  gateway,
  host,
  pickFile,
  newId,
  children,
}: {
  gateway: AgentRuntimesGateway | undefined
  host: AgentRuntimesHost
  pickFile?: () => Promise<string | null>
  newId: () => string
  children: ReactNode
}) {
  const source = useAgentRuntimesSource({ gateway, host, pickFile, newId })
  return (
    <AgentRuntimesContext.Provider value={source}>
      {children}
    </AgentRuntimesContext.Provider>
  )
}

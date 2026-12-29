import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
  type ReactNode,
} from "react"
import {
  windowAgents,
  type AgentDescriptions,
} from "../../../onboarding/model/onboarding"
import {
  LOCAL_GATEWAY_ID,
  selectGatewayRuntimes,
  useActiveWorkspace,
  useWorkspaceSelector,
} from "../../workspace"
import type {
  AgentRuntimesGateway,
  PinAnswer,
  RecheckAnswer,
  RuntimeCommandProblem,
} from "../adapters/agent-runtimes-gateway"
import {
  applied,
  catalogLaunches,
  described,
  isEnabling,
  noEnables,
  pressed,
  refused,
  type EnableFlows,
} from "../model/catalog-enable"
import {
  answered,
  asked,
  isChecking,
  isUpdating,
  noChecks,
  unasked,
  settled,
  type RuntimeChecks,
} from "../model/runtime-checks"
import {
  AgentRuntimesContext,
  canUpdate,
  type AgentRuntimesHost,
  type AgentRuntimesSource,
} from "./agent-runtimes-context"

export type AgentDescriptionsOf = (workspaceId: string) => AgentDescriptions

const onlyWindowAgents: AgentDescriptionsOf = () => windowAgents

export function useAgentRuntimesSource(options: {
  readonly descriptionsOf?: AgentDescriptionsOf
  readonly gateway: AgentRuntimesGateway | undefined
  readonly host: AgentRuntimesHost
  readonly pickFile?: () => Promise<string | null>
  readonly newId: () => string
}): AgentRuntimesSource | undefined {
  const { descriptionsOf = onlyWindowAgents, gateway, host, pickFile, newId } = options
  const activeWorkspace = useActiveWorkspace()
  const activeWorkspaceId = activeWorkspace?.activeWorkspaceId ?? LOCAL_GATEWAY_ID
  const descriptions = descriptionsOf(activeWorkspaceId)
  const currentWorkspaceRef = useRef(activeWorkspaceId)
  const generationRef = useRef(0)
  if (currentWorkspaceRef.current !== activeWorkspaceId) {
    currentWorkspaceRef.current = activeWorkspaceId
    generationRef.current += 1
  }
  const effectiveHost: AgentRuntimesHost = useMemo(
    () =>
      activeWorkspace
        ? {
            kind: activeWorkspace.isLocal ? "local" : "remote",
            name: activeWorkspace.activeGateway?.label ?? activeWorkspace.activeLabel,
          }
        : host,
    [activeWorkspace, host],
  )
  const held = useWorkspaceSelector((state) =>
    selectGatewayRuntimes(state, activeWorkspaceId),
  )
  const [checks, setShownChecks] = useState<RuntimeChecks>(noChecks)
  const current = useRef<RuntimeChecks>(noChecks)
  const latest = useRef(held)
  const update = useCallback((step: (checks: RuntimeChecks) => RuntimeChecks) => {
    current.current = step(current.current)
    setShownChecks(current.current)
  }, [])
  useEffect(() => {
    latest.current = held
    if (held) update((now) => settled(now, held))
  }, [held, update])
  const choices = useSyncExternalStore(descriptions.subscribe, descriptions.choices)
  const [enables, setShownEnables] = useState<EnableFlows>(noEnables)
  const enablesNow = useRef<EnableFlows>(noEnables)
  const enableWaiters = useRef(new Map<string, () => void>())
  const mounted = useRef(false)
  useEffect(() => {
    current.current = noChecks
    setShownChecks(noChecks)
    enablesNow.current = noEnables
    setShownEnables(noEnables)
    for (const resolve of enableWaiters.current.values()) resolve()
    enableWaiters.current.clear()
  }, [activeWorkspaceId])
  const stepEnables = useCallback((step: (flows: EnableFlows) => EnableFlows) => {
    const before = enablesNow.current
    enablesNow.current = step(before)
    setShownEnables(enablesNow.current)
    for (const agent of before.keys()) {
      if (enablesNow.current.has(agent)) continue
      enableWaiters.current.get(agent)?.()
      enableWaiters.current.delete(agent)
    }
  }, [])
  useEffect(() => {
    const waiters = enableWaiters.current
    mounted.current = true
    const stop = descriptions.subscribeStamp(() => {
      stepEnables((now) => described(now, descriptions.stamp()))
    })
    return () => {
      mounted.current = false
      stop()
      for (const resolve of waiters.values()) resolve()
      waiters.clear()
    }
  }, [stepEnables, descriptions])
  return useMemo(() => {
    if (!gateway) return undefined
    const names = Object.fromEntries(choices.map((choice) => [choice.id, choice.name]))
    const command = async <Answer extends RecheckAnswer | PinAnswer>(
      agents: readonly string[],
      send: () => Promise<Answer>,
      started: (answer: Extract<Answer, { ok: true }>) => {
        readonly gatewayEpoch: string
        readonly generations: readonly { agent: string; generation: number }[]
      },
      updating = false,
    ): Promise<RuntimeCommandProblem | undefined> => {
      const asking = latest.current
      if (!asking) return { kind: "unanswered" }
      if (agents.some((agent) => isChecking(current.current, agent)))
        return { kind: "in-progress" }
      const opGeneration = generationRef.current
      update((now) => asked(now, agents, asking, updating))
      const answer = await send().catch(() => undefined)
      if (!mounted.current || generationRef.current !== opGeneration) {
        return answer?.ok === false ? answer.problem : undefined
      }
      if (!answer?.ok) {
        update((now) => unasked(now, agents))
        return answer ? answer.problem : { kind: "unanswered" }
      }
      const begun = started(answer as Extract<Answer, { ok: true }>)
      const now = latest.current ?? asking
      update((checks) =>
        unasked(answered(checks, begun.gatewayEpoch, begun.generations, now), agents),
      )
      return undefined
    }
    return {
      host: effectiveHost,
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
      isUpdating: (agent) =>
        isUpdating(checks, agent) ||
        held?.statuses.find((status) => status.agent === agent)?.update === "running",
      update: async (agent) => {
        const agents = agent
          ? [agent]
          : (held?.statuses ?? []).filter(canUpdate).map((status) => status.agent)
        return command(
          agents,
          () => gateway.update(agent, newId()),
          (ok) => ok,
          true,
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
      catalog: catalogLaunches(choices),
      isEnabling: (agent) => isEnabling(enables, agent),
      setEnabled: async (agent, enabled, launchDigest) => {
        if (isEnabling(enablesNow.current, agent)) return { kind: "in-progress" }
        const opGeneration = generationRef.current
        stepEnables((now) => pressed(now, agent, descriptions.stamp()))
        const answer = await gateway
          .setEnabled(agent, enabled ? launchDigest : undefined, newId())
          .catch(() => undefined)
        if (!mounted.current || generationRef.current !== opGeneration) {
          return answer?.ok === false ? answer.problem : undefined
        }
        if (!answer?.ok) {
          stepEnables((now) => refused(now, agent))
          return answer ? answer.problem : { kind: "unanswered" }
        }
        const seen = new Promise<void>((resolve) =>
          enableWaiters.current.set(agent, resolve),
        )
        const target = {
          gatewayEpoch: answer.gatewayEpoch,
          snapshotId: answer.snapshotId,
        }
        stepEnables((now) => applied(now, agent, target, descriptions.stamp()))
        await seen
        return undefined
      },
    }
  }, [
    gateway,
    held,
    checks,
    effectiveHost,
    pickFile,
    newId,
    update,
    choices,
    descriptions,
    enables,
    stepEnables,
  ])
}

export function AgentRuntimesProvider({
  descriptionsOf,
  gateway,
  host,
  pickFile,
  newId,
  children,
}: {
  descriptionsOf?: AgentDescriptionsOf
  gateway: AgentRuntimesGateway | undefined
  host: AgentRuntimesHost
  pickFile?: () => Promise<string | null>
  newId: () => string
  children: ReactNode
}) {
  const source = useAgentRuntimesSource({
    descriptionsOf,
    gateway,
    host,
    pickFile,
    newId,
  })
  return (
    <AgentRuntimesContext.Provider value={source}>
      {children}
    </AgentRuntimesContext.Provider>
  )
}

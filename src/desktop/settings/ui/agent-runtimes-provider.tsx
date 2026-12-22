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
  agentChoices,
  choicesFrom,
  describedStamp,
  subscribeAgents,
  subscribeDescribedStamp,
  type AgentChoice,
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
  noChecks,
  unasked,
  settled,
  type RuntimeChecks,
} from "../model/runtime-checks"
import {
  AgentRuntimesContext,
  type AgentRuntimesHost,
  type AgentRuntimesSource,
} from "./agent-runtimes-context"

const noChoices: readonly AgentChoice[] = []

export function useAgentRuntimesSource(options: {
  readonly gateway: AgentRuntimesGateway | undefined
  readonly host: AgentRuntimesHost
  readonly pickFile?: () => Promise<string | null>
  readonly newId: () => string
}): AgentRuntimesSource | undefined {
  const { gateway, host, pickFile, newId } = options
  const activeWorkspace = useActiveWorkspace()
  const activeWorkspaceId = activeWorkspace?.activeWorkspaceId ?? LOCAL_GATEWAY_ID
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
            name: activeWorkspace.activeLabel,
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
  const localChoices = useSyncExternalStore(subscribeAgents, agentChoices)
  const [remote, setRemote] = useState<{
    readonly workspaceId: string
    readonly choices: readonly AgentChoice[]
  }>()
  const choices =
    activeWorkspaceId === LOCAL_GATEWAY_ID
      ? localChoices
      : remote?.workspaceId === activeWorkspaceId
        ? remote.choices
        : noChoices
  const describeAsk = useRef(0)
  const readRemote = useCallback(async () => {
    const workspaceId = currentWorkspaceRef.current
    describeAsk.current += 1
    const ask = describeAsk.current
    if (workspaceId === LOCAL_GATEWAY_ID || !gateway) return
    const answer = await gateway.describe()
    if (!answer || ask !== describeAsk.current) return
    setRemote({ workspaceId, choices: choicesFrom(answer) })
  }, [gateway])
  useEffect(() => {
    void readRemote()
    return () => {
      describeAsk.current += 1
    }
  }, [readRemote, activeWorkspaceId, held])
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
    const stop = subscribeDescribedStamp(() => {
      if (currentWorkspaceRef.current !== LOCAL_GATEWAY_ID) return
      stepEnables((now) => described(now, describedStamp()))
    })
    return () => {
      mounted.current = false
      stop()
      for (const resolve of waiters.values()) resolve()
      waiters.clear()
    }
  }, [stepEnables])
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
    ): Promise<RuntimeCommandProblem | undefined> => {
      const asking = latest.current
      if (!asking) return { kind: "unanswered" }
      if (agents.some((agent) => isChecking(current.current, agent)))
        return { kind: "in-progress" }
      const opGeneration = generationRef.current
      update((now) => asked(now, agents, asking))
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
        const startedWorkspaceId = currentWorkspaceRef.current
        const opGeneration = generationRef.current
        stepEnables((now) =>
          pressed(
            now,
            agent,
            startedWorkspaceId === LOCAL_GATEWAY_ID ? describedStamp() : undefined,
          ),
        )
        const answer = await gateway
          .setEnabled(agent, enabled ? launchDigest : undefined, newId())
          .catch(() => undefined)
        if (!mounted.current || generationRef.current !== opGeneration) {
          return answer?.ok === false ? answer.problem : undefined
        }
        if (!answer?.ok) {
          if (answer?.problem.kind === "launch-changed") void readRemote()
          stepEnables((now) => refused(now, agent))
          return answer ? answer.problem : { kind: "unanswered" }
        }
        if (startedWorkspaceId !== LOCAL_GATEWAY_ID) {
          await readRemote()
          if (!mounted.current || generationRef.current !== opGeneration) return undefined
          stepEnables((now) => refused(now, agent))
          return undefined
        }
        const seen = new Promise<void>((resolve) =>
          enableWaiters.current.set(agent, resolve),
        )
        const target = {
          gatewayEpoch: answer.gatewayEpoch,
          snapshotId: answer.snapshotId,
        }
        stepEnables((now) => applied(now, agent, target, describedStamp()))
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
    enables,
    stepEnables,
    readRemote,
  ])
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

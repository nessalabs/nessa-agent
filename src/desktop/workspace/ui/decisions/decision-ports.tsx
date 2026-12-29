import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  useSyncExternalStore,
  type ReactNode,
} from "react"
import type { DecisionInsightsSource, DecisionsCallSource } from "../../application/ports"
import {
  emptyHelperQueue,
  type DecisionInsights,
  type HelperQueue,
  type ProjectRule,
  type ProjectRulesList,
} from "../../model/decision-insights"
import { callIdle, type CallState } from "../../model/decisions-call"

interface DecisionPorts {
  readonly insights: DecisionInsightsSource | null
  readonly call: DecisionsCallSource | null
}

const DecisionPortsContext = createContext<DecisionPorts>({ insights: null, call: null })

export function DecisionPortsProvider({
  insights,
  call,
  children,
}: {
  insights: DecisionInsightsSource | undefined
  call: DecisionsCallSource | undefined
  children: ReactNode
}) {
  const current = useMemo<DecisionPorts>(
    () => ({ insights: insights ?? null, call: call ?? null }),
    [insights, call],
  )
  return (
    <DecisionPortsContext.Provider value={current}>
      {children}
    </DecisionPortsContext.Provider>
  )
}

export function useInsightsSource(): DecisionInsightsSource | null {
  return useContext(DecisionPortsContext).insights
}

export function useCallSource(): DecisionsCallSource | null {
  return useContext(DecisionPortsContext).call
}

export function useScreensV2(): boolean {
  const ports = useContext(DecisionPortsContext)
  return ports.insights !== null || ports.call !== null
}

const unsubscribed = () => () => {}

function useSourceRevision(
  source: { subscribe(listener: () => void): () => void } | null,
) {
  const [revision, setRevision] = useState(0)
  useEffect(() => source?.subscribe(() => setRevision((at) => at + 1)), [source])
  return revision
}

export type InsightsRead =
  | { readonly state: "reading"; readonly insights?: DecisionInsights }
  | { readonly state: "read"; readonly insights: DecisionInsights }
  | { readonly state: "failed"; readonly insights?: DecisionInsights }

export function useInsights(projectId: string | null): {
  readonly read: InsightsRead
  readonly retry: () => void
} {
  const source = useInsightsSource()
  const revision = useSourceRevision(source)
  const workspace = source?.workspaceId?.() ?? ""
  const [tries, setTries] = useState(0)
  const [held, setHeld] = useState<{
    readonly source: DecisionInsightsSource
    readonly workspace: string
    readonly projectId: string | null
    readonly insights?: DecisionInsights
    readonly state: InsightsRead["state"]
  }>()
  useEffect(() => {
    if (!source) {
      setHeld(undefined)
      return
    }
    let current = true
    setHeld((was) => ({
      source,
      workspace,
      projectId,
      state: "reading",
      ...(was &&
      was.source === source &&
      was.workspace === workspace &&
      was.projectId === projectId &&
      was.insights
        ? { insights: was.insights }
        : {}),
    }))
    source.read(projectId).then(
      (insights) => {
        if (current) setHeld({ source, workspace, projectId, state: "read", insights })
      },
      (error: unknown) => {
        console.error("Reading decision insights failed", error)
        if (current)
          setHeld((was) => ({
            source,
            workspace,
            projectId,
            state: "failed",
            ...(was &&
            was.source === source &&
            was.workspace === workspace &&
            was.projectId === projectId &&
            was.insights
              ? { insights: was.insights }
              : {}),
          }))
      },
    )
    return () => {
      current = false
    }
  }, [source, workspace, projectId, revision, tries])
  const retry = useCallback(() => setTries((at) => at + 1), [])
  const sameScope =
    source !== null &&
    held !== undefined &&
    held.source === source &&
    held.workspace === workspace &&
    held.projectId === projectId
  const mine = sameScope ? held.insights : undefined
  const read: InsightsRead =
    sameScope && held.state === "read" && mine
      ? { state: "read", insights: mine }
      : sameScope && held.state === "failed"
        ? { state: "failed", ...(mine ? { insights: mine } : {}) }
        : { state: "reading", ...(mine ? { insights: mine } : {}) }
  return { read, retry }
}

export function useProjectRules(
  projectId: string | null | undefined,
): ProjectRulesList | undefined {
  const { rules, truncated } = useProjectRulesRead(projectId)
  return useMemo(
    () => (rules === undefined ? undefined : { rules, truncated }),
    [rules, truncated],
  )
}

export function useProjectRulesRead(projectId: string | null | undefined): {
  readonly rules?: readonly ProjectRule[]
  readonly truncated: boolean
  readonly failed: boolean
  readonly retry: () => void
} {
  const source = useInsightsSource()
  const revision = useSourceRevision(source)
  const workspace = source?.workspaceId?.() ?? ""
  const [attempt, setAttempt] = useState(0)
  const [held, setHeld] = useState<{
    readonly source: DecisionInsightsSource
    readonly workspace: string
    readonly projectId: string | null
    readonly list?: ProjectRulesList
    readonly failed?: true
  }>()
  useEffect(() => {
    if (!source || projectId === undefined || projectId === "") {
      setHeld(undefined)
      return
    }
    setHeld((was) =>
      was &&
      was.source === source &&
      was.workspace === workspace &&
      was.projectId === projectId &&
      !was.failed
        ? was
        : undefined,
    )
    let current = true
    source.rules(projectId).then(
      (list) => {
        if (current) setHeld({ source, workspace, projectId, list })
      },
      (error: unknown) => {
        console.error("Reading project rules failed", error)
        if (current) setHeld({ source, workspace, projectId, failed: true })
      },
    )
    return () => {
      current = false
    }
  }, [source, workspace, projectId, revision, attempt])
  const retry = useCallback(() => setAttempt((was) => was + 1), [])
  const mine =
    source &&
    held &&
    held.source === source &&
    held.workspace === workspace &&
    held.projectId === projectId
      ? held
      : undefined
  return {
    ...(mine?.list ? { rules: mine.list.rules } : {}),
    truncated: mine?.list?.truncated === true,
    failed: mine?.failed === true,
    retry,
  }
}

export function useHelperQueue(): HelperQueue {
  const source = useInsightsSource()
  const subscribe = useCallback(
    (listener: () => void) => (source ? source.subscribe(listener) : unsubscribed()),
    [source],
  )
  return useSyncExternalStore(subscribe, () => source?.queue() ?? emptyHelperQueue)
}

export function useCallState(): CallState {
  const source = useCallSource()
  const subscribe = useCallback(
    (listener: () => void) => (source ? source.subscribe(listener) : unsubscribed()),
    [source],
  )
  return useSyncExternalStore(subscribe, () => source?.read() ?? callIdle)
}

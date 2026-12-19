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
  const [tries, setTries] = useState(0)
  const [held, setHeld] = useState<{
    readonly projectId: string | null
    readonly insights?: DecisionInsights
    readonly state: InsightsRead["state"]
  }>({ projectId, state: "reading" })
  useEffect(() => {
    if (!source) return
    let current = true
    setHeld((was) => ({
      projectId,
      state: "reading",
      ...(was.projectId === projectId && was.insights ? { insights: was.insights } : {}),
    }))
    source.read(projectId).then(
      (insights) => {
        if (current) setHeld({ projectId, state: "read", insights })
      },
      (error: unknown) => {
        console.error("Reading decision insights failed", error)
        if (current)
          setHeld((was) => ({
            projectId,
            state: "failed",
            ...(was.projectId === projectId && was.insights
              ? { insights: was.insights }
              : {}),
          }))
      },
    )
    return () => {
      current = false
    }
  }, [source, projectId, revision, tries])
  const retry = useCallback(() => setTries((at) => at + 1), [])
  const mine = held.projectId === projectId ? held.insights : undefined
  const read: InsightsRead =
    held.projectId === projectId && held.state === "read" && mine
      ? { state: "read", insights: mine }
      : held.projectId === projectId && held.state === "failed"
        ? { state: "failed", ...(mine ? { insights: mine } : {}) }
        : { state: "reading", ...(mine ? { insights: mine } : {}) }
  return { read, retry }
}

export function useProjectRules(
  projectId: string | undefined,
): readonly ProjectRule[] | undefined {
  const source = useInsightsSource()
  const revision = useSourceRevision(source)
  const [held, setHeld] = useState<{
    readonly projectId: string
    readonly rules: readonly ProjectRule[]
  }>()
  useEffect(() => {
    if (!source || !projectId) return
    let current = true
    source.rules(projectId).then(
      (rules) => {
        if (current) setHeld({ projectId, rules })
      },
      (error: unknown) => console.error("Reading project rules failed", error),
    )
    return () => {
      current = false
    }
  }, [source, projectId, revision])
  return held && held.projectId === projectId ? held.rules : undefined
}

export function useHelperQueue(): HelperQueue {
  const source = useInsightsSource()
  return useSyncExternalStore(
    source?.subscribe ?? unsubscribed,
    () => source?.queue() ?? emptyHelperQueue,
  )
}

export function useCallState(): CallState {
  const source = useCallSource()
  return useSyncExternalStore(
    source?.subscribe ?? unsubscribed,
    () => source?.read() ?? callIdle,
  )
}

import {
  createContext,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useSyncExternalStore,
  type ReactNode,
} from "react"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectAtWork, selectGateway } from "../../adapters/store/selectors"
import { chatGateway } from "../../application/workspace-state"
import type { WorkSource } from "../../application/ports"
import {
  canAsk,
  noWork,
  stepWork,
  type WorkChange,
  type WorkEvent,
  type WorkState,
} from "../../model/chat-work"

export class WorkReads {
  private readonly states = new Map<string, WorkState>()
  private readonly listeners = new Set<() => void>()

  constructor(private readonly source: WorkSource) {}

  subscribe = (listener: () => void) => {
    this.listeners.add(listener)
    return () => {
      this.listeners.delete(listener)
    }
  }

  get(sessionId: string): WorkState {
    return this.states.get(sessionId) ?? noWork
  }

  refresh(sessionId: string) {
    const ticket = this.get(sessionId).latest + 1
    this.apply(sessionId, { kind: "read", ticket })
    this.source.read(sessionId).then(
      (work) => this.apply(sessionId, { kind: "told", ticket, work }),
      (error: unknown) => {
        console.warn("Where a chat's work stands could not be read", error)
        this.apply(sessionId, { kind: "unread", ticket })
      },
    )
  }

  look(sessionId: string) {
    this.apply(sessionId, { kind: "looked" })
    this.refresh(sessionId)
  }

  async change(sessionId: string, change: WorkChange) {
    if (!canAsk(this.get(sessionId), change)) return
    this.apply(sessionId, { kind: "asked", change })
    const answer = await this.source.change(sessionId, change)
    this.apply(sessionId, { kind: "ended", answer })
    this.refresh(sessionId)
  }

  private apply(sessionId: string, event: WorkEvent) {
    const before = this.get(sessionId)
    const after = stepWork(before, event)
    if (after === before) return
    this.states.set(sessionId, after)
    this.listeners.forEach((listener) => listener())
  }
}

const WorkContext = createContext<WorkReads | null>(null)

export function WorkProvider({
  source,
  children,
}: {
  source: WorkSource | undefined
  children: ReactNode
}) {
  const reads = useMemo(() => (source ? new WorkReads(source) : null), [source])
  return <WorkContext.Provider value={reads}>{children}</WorkContext.Provider>
}

const unsubscribed = () => () => {}

export function useWork(sessionId: string) {
  const reads = useContext(WorkContext)
  const gatewayId = useWorkspaceSelector((state) =>
    chatGateway(state.workspace, sessionId),
  )
  const isAway = useWorkspaceSelector((state) => {
    const status = selectGateway(state, gatewayId)?.status
    return status !== undefined && status !== "connected"
  })
  const isWorking = useWorkspaceSelector((state) => selectAtWork(state, sessionId))
  const state = useSyncExternalStore(reads?.subscribe ?? unsubscribed, () =>
    reads ? reads.get(sessionId) : noWork,
  )
  useEffect(() => {
    if (!isAway) reads?.look(sessionId)
  }, [reads, sessionId, gatewayId, isAway])
  useEffect(() => {
    if (isAway) return
    const comesBack = () => reads?.refresh(sessionId)
    window.addEventListener("focus", comesBack)
    return () => window.removeEventListener("focus", comesBack)
  }, [reads, sessionId, isAway])
  const was = useRef({ sessionId, isWorking })
  useEffect(() => {
    const before = was.current
    was.current = { sessionId, isWorking }
    if (before.sessionId === sessionId && before.isWorking && !isWorking)
      reads?.look(sessionId)
  }, [reads, sessionId, isWorking])
  return useMemo(
    () => ({
      state,
      isWorking,
      change: (change: WorkChange) => void reads?.change(sessionId, change),
    }),
    [reads, sessionId, state, isWorking],
  )
}

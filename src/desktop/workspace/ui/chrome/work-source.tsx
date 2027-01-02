import {
  createContext,
  useContext,
  useEffect,
  useMemo,
  useSyncExternalStore,
  type ReactNode,
} from "react"
import type { SetupSource, WorkSource } from "../../application/ports"
import {
  canAsk,
  isCombining,
  noWork,
  stepWork,
  type WorkChange,
  type WorkEvent,
  type WorkState,
} from "../../model/chat-work"
import { useFreshReads } from "./fresh-reads"
import { SetupProvider } from "./setup-source"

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
  setups,
  children,
}: {
  source: WorkSource | undefined
  setups?: SetupSource
  children: ReactNode
}) {
  const reads = useMemo(() => (source ? new WorkReads(source) : null), [source])
  return (
    <WorkContext.Provider value={reads}>
      <SetupProvider source={setups}>{children}</SetupProvider>
    </WorkContext.Provider>
  )
}

const looksAgainMs = 1_000

const unsubscribed = () => () => {}

export function useWork(sessionId: string) {
  const reads = useContext(WorkContext)
  const state = useSyncExternalStore(reads?.subscribe ?? unsubscribed, () =>
    reads ? reads.get(sessionId) : noWork,
  )
  const { isWorking } = useFreshReads(sessionId, reads)
  const waits = isCombining(state) && !isWorking && state.over === state.latest
  useEffect(() => {
    if (!waits) return
    const again = window.setTimeout(() => reads?.refresh(sessionId), looksAgainMs)
    return () => window.clearTimeout(again)
  }, [reads, sessionId, waits])
  return useMemo(
    () => ({
      state,
      isWorking,
      change: (change: WorkChange) => void reads?.change(sessionId, change),
    }),
    [reads, sessionId, state, isWorking],
  )
}

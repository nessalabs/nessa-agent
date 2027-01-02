import {
  createContext,
  useContext,
  useEffect,
  useMemo,
  useSyncExternalStore,
  type ReactNode,
} from "react"
import type { ChangesSource } from "../../application/ports"
import {
  noTurns,
  stepTurns,
  type ChangedTurn,
  type TurnsEvent,
  type TurnsState,
} from "../../model/changed-turns"
import { useFreshReads } from "./fresh-reads"

export class TurnReads {
  private readonly states = new Map<string, TurnsState>()
  private readonly listeners = new Set<() => void>()

  constructor(private readonly source: Pick<ChangesSource, "turns">) {}

  subscribe = (listener: () => void) => {
    this.listeners.add(listener)
    return () => {
      this.listeners.delete(listener)
    }
  }

  get(sessionId: string): TurnsState {
    return this.states.get(sessionId) ?? noTurns
  }

  refresh(sessionId: string) {
    const ticket = this.get(sessionId).issued + 1
    this.apply(sessionId, { kind: "read", ticket })
    this.source.turns(sessionId).then(
      (turns) => this.apply(sessionId, { kind: "told", ticket, turns }),
      (error: unknown) =>
        console.warn("What a chat's turns changed could not be read", error),
    )
  }

  look(sessionId: string) {
    this.refresh(sessionId)
  }

  private apply(sessionId: string, event: TurnsEvent) {
    const before = this.get(sessionId)
    const after = stepTurns(before, event)
    if (after === before) return
    this.states.set(sessionId, after)
    this.listeners.forEach((listener) => listener())
  }
}

const TurnsContext = createContext<TurnReads | null>(null)

export function ChangedTurnsProvider({
  source,
  children,
}: {
  source: Pick<ChangesSource, "turns"> | undefined
  children: ReactNode
}) {
  const reads = useMemo(() => (source ? new TurnReads(source) : null), [source])
  return <TurnsContext.Provider value={reads}>{children}</TurnsContext.Provider>
}

const unsubscribed = () => () => {}

export function useChangedTurns(sessionId: string): readonly ChangedTurn[] {
  const reads = useContext(TurnsContext)
  return useSyncExternalStore(reads?.subscribe ?? unsubscribed, () =>
    reads ? reads.get(sessionId).turns : noTurns.turns,
  )
}

export function useFreshTurns(sessionId: string): readonly ChangedTurn[] {
  useFreshReads(sessionId, useContext(TurnsContext))
  return useChangedTurns(sessionId)
}

export function useTurnsReadOnOpen(sessionId: string): readonly ChangedTurn[] {
  const reads = useContext(TurnsContext)
  useEffect(() => reads?.refresh(sessionId), [reads, sessionId])
  return useChangedTurns(sessionId)
}

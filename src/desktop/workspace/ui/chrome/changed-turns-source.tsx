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
  standingTurn,
  stepTurns,
  type ChangedTurn,
  type StandingTurn,
  type TurnsEvent,
  type TurnsState,
} from "../../model/changed-turns"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectTranscript } from "../../adapters/store/selectors"
import { latestTurnIds } from "../../model/message-turn"
import type { Message } from "../../model/transcript"
import { useFreshReads } from "./fresh-reads"

const stillKeepingMs = 1_000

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
      ({ turns, isKeeping }) => {
        this.apply(sessionId, { kind: "told", ticket, turns })
        if (isKeeping) this.askAgain(sessionId, ticket)
      },
      (error: unknown) =>
        console.warn("What a chat's turns changed could not be read", error),
    )
  }

  private askAgain(sessionId: string, ticket: number) {
    setTimeout(() => {
      const isNewest = this.get(sessionId).issued === ticket
      if (isNewest && this.listeners.size > 0) this.refresh(sessionId)
    }, stillKeepingMs)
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

const noMessages: readonly Message[] = []

export function useStandingTurn(sessionId: string): StandingTurn | null {
  const turns = useChangedTurns(sessionId)
  const messages = useWorkspaceSelector(
    (state) => selectTranscript(state, sessionId)?.messages ?? noMessages,
  )
  return useMemo(() => standingTurn(turns, latestTurnIds(messages)), [turns, messages])
}

export function useFreshStandingTurn(sessionId: string): StandingTurn | null {
  useFreshReads(sessionId, useContext(TurnsContext))
  return useStandingTurn(sessionId)
}

export function useTurnsReadOnOpen(sessionId: string): readonly ChangedTurn[] {
  const reads = useContext(TurnsContext)
  useEffect(() => reads?.refresh(sessionId), [reads, sessionId])
  return useChangedTurns(sessionId)
}

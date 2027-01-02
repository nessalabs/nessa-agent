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
import { useFreshReads } from "./fresh-reads"

const firstAskMs = 1_000
const lastAskMs = 10_000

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

  async refresh(sessionId: string) {
    const ticket = this.get(sessionId).issued + 1
    this.apply(sessionId, { kind: "read", ticket })
    try {
      const told = await this.source.turns(sessionId)
      this.apply(sessionId, { kind: "told", ticket, told })
    } catch (error) {
      console.warn("What a chat's turns changed could not be read", error)
    }
  }

  look(sessionId: string) {
    void this.refresh(sessionId)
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

function useTurnsState(reads: TurnReads | null, sessionId: string): TurnsState {
  return useSyncExternalStore(reads?.subscribe ?? unsubscribed, () =>
    reads ? reads.get(sessionId) : noTurns,
  )
}

export function useChangedTurns(sessionId: string): readonly ChangedTurn[] {
  return useTurnsState(useContext(TurnsContext), sessionId).turns
}

const between = "\n"

export function useStandingTurn(sessionId: string): StandingTurn | null {
  const turns = useChangedTurns(sessionId)
  const latest = useWorkspaceSelector((state) =>
    latestTurnIds(selectTranscript(state, sessionId)?.messages ?? []).join(between),
  )
  return useMemo(() => standingTurn(turns, latest.split(between)), [turns, latest])
}

export function useFreshStandingTurn(sessionId: string): StandingTurn | null {
  const reads = useContext(TurnsContext)
  const { isAway, isWorking } = useFreshReads(sessionId, reads)
  useAskedAgain(sessionId, reads, !isAway && !isWorking)
  return useStandingTurn(sessionId)
}

function useAskedAgain(sessionId: string, reads: TurnReads | null, isIdle: boolean) {
  const { isKeeping } = useTurnsState(reads, sessionId)
  useEffect(() => {
    if (!reads || !isKeeping || !isIdle) return
    let next: ReturnType<typeof setTimeout>
    let isOver = false
    const asksAfter = (wait: number) => {
      next = setTimeout(async () => {
        await reads.refresh(sessionId)
        if (!isOver) asksAfter(Math.min(wait * 2, lastAskMs))
      }, wait)
    }
    asksAfter(firstAskMs)
    return () => {
      isOver = true
      clearTimeout(next)
    }
  }, [reads, sessionId, isKeeping, isIdle])
}

export function useTurnsReadOnOpen(sessionId: string): readonly ChangedTurn[] {
  const reads = useContext(TurnsContext)
  useEffect(() => void reads?.refresh(sessionId), [reads, sessionId])
  return useChangedTurns(sessionId)
}

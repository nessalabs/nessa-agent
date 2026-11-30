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
  sideKey,
  sidesToAsk,
  noChanges,
  reading,
  stepChanges,
  type ChangesEvent,
  type ChangesState,
} from "../../model/changes"

export class ChangeReads {
  private readonly states = new Map<string, ChangesState>()
  private readonly listeners = new Set<() => void>()
  private seq = 0

  constructor(readonly source: ChangesSource) {}

  subscribe = (listener: () => void) => {
    this.listeners.add(listener)
    return () => {
      this.listeners.delete(listener)
    }
  }

  get(sessionId: string): ChangesState {
    return this.states.get(sessionId) ?? noChanges
  }

  refresh(sessionId: string, own = true) {
    this.seq += 1
    const seq = this.seq
    this.apply(sessionId, { kind: "read", seq, own })
    this.source.read(sessionId).then(
      (listing) => {
        const before = this.get(sessionId)
        this.apply(sessionId, { kind: "listed", seq, listing })
        const after = this.get(sessionId)
        if (listing.state === "moved" && after.moved > before.moved)
          this.refresh(sessionId, false)
      },
      (error: unknown) =>
        this.apply(sessionId, { kind: "listFailed", seq, message: messageOf(error) }),
    )
    this.source.guide(sessionId).then(
      (answer) => this.apply(sessionId, { kind: "guideRead", seq, answer }),
      (error: unknown) => console.error("Reading a change's guide failed", error),
    )
  }

  need(sessionId: string, paths: readonly string[]) {
    const state = this.get(sessionId)
    const listing = state.listing
    if (listing?.state !== "ready") return
    const asked = sidesToAsk(state, paths)
    if (asked.length === 0) return
    const version = listing.version
    this.apply(sessionId, { kind: "fileAsked", version, paths })
    for (const { file, side } of asked) {
      const path = file.path
      this.source.file(sessionId, version, file, side).then(
        (answer) => {
          const pending = reading(this.get(sessionId))
          this.apply(sessionId, { kind: "fileRead", version, path, side, answer })
          if (
            !pending &&
            this.get(sessionId).texts.get(sideKey(path, side))?.state === "stale"
          )
            this.refresh(sessionId, false)
        },
        (error: unknown) =>
          this.apply(sessionId, {
            kind: "fileRead",
            version,
            path,
            side,
            answer: { state: "error", message: messageOf(error) },
          }),
      )
    }
  }

  private apply(sessionId: string, event: ChangesEvent) {
    const before = this.get(sessionId)
    const after = stepChanges(before, event)
    if (after === before) return
    this.states.set(sessionId, after)
    this.listeners.forEach((listener) => listener())
  }
}

function messageOf(error: unknown): string {
  return error instanceof Error && error.message
    ? error.message
    : "The change could not be read"
}

const ChangesContext = createContext<ChangeReads | null>(null)

export function ChangesProvider({
  source,
  children,
}: {
  source: ChangesSource | undefined
  children: ReactNode
}) {
  const reads = useMemo(() => (source ? new ChangeReads(source) : null), [source])
  return <ChangesContext.Provider value={reads}>{children}</ChangesContext.Provider>
}

const unsubscribed = () => () => {}

export interface Changes {
  readonly state: ChangesState
  readonly refresh: () => void
  readonly need: (paths: readonly string[]) => void
}

export function useChanges(
  sessionId: string,
  { readOnOpen }: { readOnOpen: boolean },
): Changes | null {
  const reads = useContext(ChangesContext)
  const state = useSyncExternalStore(reads?.subscribe ?? unsubscribed, () =>
    reads ? reads.get(sessionId) : noChanges,
  )
  useEffect(() => {
    if (readOnOpen) reads?.refresh(sessionId)
  }, [reads, sessionId, readOnOpen])
  return useMemo(
    () =>
      reads
        ? {
            state,
            refresh: () => reads.refresh(sessionId),
            need: (paths: readonly string[]) => reads.need(sessionId, paths),
          }
        : null,
    [reads, sessionId, state],
  )
}

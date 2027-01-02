import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { chatGateway } from "../../application/workspace-state"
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
  type ChangedFile,
  type ChangesEvent,
  type ChangesState,
  type Side,
} from "../../model/changes"
import { parseQualifiedId } from "../../model/gateway-id"
import { ChangedTurnsProvider } from "./changed-turns-source"

export interface ChangesPlace {
  readonly sessionId: string
  readonly turnId: string | null
}

const placeKey = ({ sessionId, turnId }: ChangesPlace) =>
  turnId === null ? sessionId : JSON.stringify([sessionId, turnId])

export class ChangeReads {
  private readonly states = new Map<string, ChangesState>()
  private readonly listeners = new Set<() => void>()
  private readonly lanes = new Lanes(sideReadsAtOnce)
  private seq = 0

  constructor(readonly source: ChangesSource) {}

  subscribe = (listener: () => void) => {
    this.listeners.add(listener)
    return () => {
      this.listeners.delete(listener)
    }
  }

  get(at: ChangesPlace): ChangesState {
    return this.states.get(placeKey(at)) ?? noChanges
  }

  refresh(at: ChangesPlace, own = true) {
    this.seq += 1
    const seq = this.seq
    this.apply(at, { kind: "read", seq, own })
    this.source.read(at.sessionId, at.turnId).then(
      (listing) => {
        const before = this.get(at)
        this.apply(at, { kind: "listed", seq, listing })
        const after = this.get(at)
        if (listing.state === "moved" && after.moved > before.moved)
          this.refresh(at, false)
      },
      (error: unknown) =>
        this.apply(at, { kind: "listFailed", seq, message: messageOf(error) }),
    )
    if (at.turnId !== null) return
    this.source.guide(at.sessionId).then(
      (answer) => this.apply(at, { kind: "guideRead", seq, answer }),
      (error: unknown) => console.error("Reading a change's guide failed", error),
    )
  }

  need(at: ChangesPlace, paths: readonly string[]) {
    const state = this.get(at)
    const listing = state.listing
    if (listing?.state !== "ready") return
    const asked = sidesToAsk(state, paths)
    if (asked.length === 0) return
    const version = listing.version
    this.apply(at, { kind: "fileAsked", version, paths })
    const gateway = parseQualifiedId(at.sessionId).gatewayId
    for (const { file, side } of asked) {
      const path = file.path
      this.lanes.run(gateway, () => {
        const now = this.get(at)
        const waiting =
          now.listing?.state === "ready" &&
          now.listing.version === version &&
          now.texts.get(sideKey(path, side))?.state === "loading"
        return waiting ? this.read(at, version, file, side) : Promise.resolve()
      })
    }
  }

  private read(at: ChangesPlace, version: string, file: ChangedFile, side: Side) {
    const path = file.path
    return this.source.file(at.sessionId, version, file, side).then(
      (answer) => {
        const pending = reading(this.get(at))
        this.apply(at, { kind: "fileRead", version, path, side, answer })
        if (!pending && this.get(at).texts.get(sideKey(path, side))?.state === "stale")
          this.refresh(at, false)
      },
      (error: unknown) =>
        this.apply(at, {
          kind: "fileRead",
          version,
          path,
          side,
          answer: { state: "error", message: messageOf(error) },
        }),
    )
  }

  private apply(at: ChangesPlace, event: ChangesEvent) {
    const before = this.get(at)
    const after = stepChanges(before, event)
    if (after === before) return
    this.states.set(placeKey(at), after)
    this.listeners.forEach((listener) => listener())
  }
}

export const sideReadsAtOnce = 2

export class Lanes {
  private readonly running = new Map<string, number>()
  private readonly waiting = new Map<string, (() => void)[]>()

  constructor(private readonly width: number) {}

  run(lane: string, task: () => Promise<unknown>) {
    const start = () => {
      this.running.set(lane, (this.running.get(lane) ?? 0) + 1)
      void task()
        .catch(() => undefined)
        .then(() => {
          this.running.set(lane, (this.running.get(lane) ?? 1) - 1)
          this.waiting.get(lane)?.shift()?.()
        })
    }
    if ((this.running.get(lane) ?? 0) < this.width) start()
    else this.waiting.set(lane, [...(this.waiting.get(lane) ?? []), start])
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
  return (
    <ChangesContext.Provider value={reads}>
      <ChangedTurnsProvider source={source}>{children}</ChangedTurnsProvider>
    </ChangesContext.Provider>
  )
}

const unsubscribed = () => () => {}

export interface Changes {
  readonly state: ChangesState
  readonly refresh: () => void
  readonly need: (paths: readonly string[]) => void
}

export function useChanges(
  sessionId: string,
  { readOnOpen, turnId = null }: { readOnOpen: boolean; turnId?: string | null },
): Changes | null {
  const reads = useContext(ChangesContext)
  const at = useMemo(() => ({ sessionId, turnId }), [sessionId, turnId])
  const gatewayId = useWorkspaceSelector((state) =>
    chatGateway(state.workspace, sessionId),
  )
  const state = useSyncExternalStore(reads?.subscribe ?? unsubscribed, () =>
    reads ? reads.get(at) : noChanges,
  )
  useEffect(() => {
    if (readOnOpen) reads?.refresh(at)
  }, [reads, at, gatewayId, readOnOpen])
  return useMemo(
    () =>
      reads
        ? {
            state,
            refresh: () => reads.refresh(at),
            need: (paths: readonly string[]) => reads.need(at, paths),
          }
        : null,
    [reads, at, state],
  )
}

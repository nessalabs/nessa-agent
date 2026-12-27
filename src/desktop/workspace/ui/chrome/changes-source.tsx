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
    const gateway = parseQualifiedId(sessionId).gatewayId
    for (const { file, side } of asked) {
      const path = file.path
      this.lanes.run(gateway, () => {
        const now = this.get(sessionId)
        const waiting =
          now.listing?.state === "ready" &&
          now.listing.version === version &&
          now.texts.get(sideKey(path, side))?.state === "loading"
        return waiting ? this.read(sessionId, version, file, side) : Promise.resolve()
      })
    }
  }

  private read(sessionId: string, version: string, file: ChangedFile, side: Side) {
    const path = file.path
    return this.source.file(sessionId, version, file, side).then(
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

  private apply(sessionId: string, event: ChangesEvent) {
    const before = this.get(sessionId)
    const after = stepChanges(before, event)
    if (after === before) return
    this.states.set(sessionId, after)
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
  const gatewayId = useWorkspaceSelector((state) =>
    chatGateway(state.workspace, sessionId),
  )
  const state = useSyncExternalStore(reads?.subscribe ?? unsubscribed, () =>
    reads ? reads.get(sessionId) : noChanges,
  )
  useEffect(() => {
    if (readOnOpen) reads?.refresh(sessionId)
  }, [reads, sessionId, gatewayId, readOnOpen])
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

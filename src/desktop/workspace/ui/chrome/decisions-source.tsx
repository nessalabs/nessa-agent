/**
 * Where Chat context reads a chat's decisions. Asking the gateway is a
 * request leaving the process, so composition supplies the source
 * (`main.tsx`); tests supply their own, and a window with none shows no
 * Decisions section.
 */
import {
  createContext,
  useContext,
  useEffect,
  useMemo,
  useSyncExternalStore,
  type ReactNode,
} from "react"
import type { DecisionSource } from "../../application/ports"
import type { Decision } from "../../model/decisions"
import type { OwnerAsk } from "../../model/workspace-index"
import {
  readAnswered,
  readAsked,
  readFailed,
  type HeldDecisions,
} from "../../model/decision-reads"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectSession } from "../../adapters/store/selectors"

class DecisionReads {
  private readonly held = new Map<string, HeldDecisions>()
  private readonly asked = new Map<string, string | undefined>()
  private readonly watching = new Map<string, number>()
  private readonly listeners = new Set<() => void>()
  private reads = 0
  private changes = 0
  private cached:
    | {
        readonly key: string
        readonly changes: number
        readonly found: ReadonlyMap<string, DecisionsRead>
      }
    | undefined

  constructor(readonly source: DecisionSource) {}

  subscribe = (listener: () => void) => {
    this.listeners.add(listener)
    return () => {
      this.listeners.delete(listener)
    }
  }

  get(sessionId: string): HeldDecisions | undefined {
    return this.held.get(sessionId)
  }

  many(key: string): ReadonlyMap<string, DecisionsRead> {
    const cached = this.cached
    if (cached && cached.key === key && cached.changes === this.changes)
      return cached.found
    const found = new Map<string, DecisionsRead>()
    for (const sessionId of key ? key.split("\n") : []) {
      const held = this.held.get(sessionId)
      const retry = () => this.retry(sessionId)
      found.set(
        sessionId,
        held
          ? {
              state: held.state,
              ...(held.decisions ? { decisions: held.decisions } : {}),
              retry,
            }
          : { state: "reading", retry },
      )
    }
    this.cached = { key, changes: this.changes, found }
    return found
  }

  watch(sessionId: string, asked: string | undefined): () => void {
    const count = this.watching.get(sessionId) ?? 0
    this.watching.set(sessionId, count + 1)
    if (count === 0 || this.asked.get(sessionId) !== asked) this.read(sessionId, asked)
    return () => {
      const left = (this.watching.get(sessionId) ?? 1) - 1
      if (left > 0) this.watching.set(sessionId, left)
      else this.watching.delete(sessionId)
    }
  }

  retry(sessionId: string) {
    this.read(sessionId, this.asked.get(sessionId))
  }

  readNow = (sessionId: string): Promise<readonly Decision[] | undefined> =>
    this.read(sessionId, this.asked.get(sessionId))

  /** Read every chat something shows again: what the person's settings decide changed. */
  refresh = () => {
    for (const sessionId of this.watching.keys()) this.retry(sessionId)
  }

  private read(sessionId: string, asked: string | undefined) {
    const current = ++this.reads
    this.asked.set(sessionId, asked)
    this.set(sessionId, readAsked(this.held.get(sessionId), current))
    return this.source.decisions(sessionId).then(
      (decisions) => {
        this.settle(sessionId, (held) => readAnswered(held, current, decisions))
        return decisions
      },
      (error: unknown) => {
        console.error("Reading a chat's decisions failed", error)
        this.settle(sessionId, (held) => readFailed(held, current))
        return undefined
      },
    )
  }

  private settle(sessionId: string, next: (held: HeldDecisions) => HeldDecisions) {
    const held = this.held.get(sessionId)
    if (!held) return
    const after = next(held)
    if (after !== held) this.set(sessionId, after)
  }

  private set(sessionId: string, held: HeldDecisions) {
    this.held.set(sessionId, held)
    this.changes += 1
    this.listeners.forEach((listener) => listener())
  }
}

const DecisionsContext = createContext<DecisionReads | null>(null)

export function DecisionsProvider({
  source,
  children,
}: {
  source: DecisionSource | undefined
  children: ReactNode
}) {
  const reads = useMemo(() => (source ? new DecisionReads(source) : null), [source])
  return <DecisionsContext.Provider value={reads}>{children}</DecisionsContext.Provider>
}

const nothingToRefresh = () => {}

/**
 * Reads every shown chat's decisions again: for Settings to call once the
 * person's decision settings are saved, since they move every countdown.
 */
export function useRefreshDecisions(): () => void {
  return useContext(DecisionsContext)?.refresh ?? nothingToRefresh
}

function askKey(ask: OwnerAsk | undefined): string | undefined {
  return ask && `${ask.askId} ${ask.shownAtMs ?? ""}`
}

const noRead = () => Promise.resolve(undefined)

export function useReadDecisionsNow(): (
  sessionId: string,
) => Promise<readonly Decision[] | undefined> {
  return useContext(DecisionsContext)?.readNow ?? noRead
}

/** The window's decisions source, for what a decision's controls change. */
export function useDecisionSource(): DecisionSource | null {
  return useContext(DecisionsContext)?.source ?? null
}

export type DecisionsRead =
  | { readonly state: "none" }
  | {
      readonly state: "reading" | "read" | "failed"
      readonly decisions?: readonly Decision[]
      readonly retry: () => void
    }

const unsubscribed = () => () => {}

/**
 * A chat's decisions, read again whenever its list row's ask changes (a new
 * ask replaces the last, and the person's answer settles it), and when
 * asked to retry. A read for another chat is never shown for this one.
 */
export function useDecisions(sessionId: string): DecisionsRead {
  const reads = useContext(DecisionsContext)
  const asked = useWorkspaceSelector((state) =>
    askKey(selectSession(state, sessionId)?.ask),
  )
  const held = useSyncExternalStore(reads?.subscribe ?? unsubscribed, () =>
    reads?.get(sessionId),
  )
  useEffect(() => reads?.watch(sessionId, asked), [reads, sessionId, asked])
  const retry = useMemo(() => () => reads?.retry(sessionId), [reads, sessionId])
  if (!reads) return { state: "none" }
  if (!held) return { state: "reading", retry }
  return {
    state: held.state,
    ...(held.decisions ? { decisions: held.decisions } : {}),
    retry,
  }
}

export function useDecisionRecords(
  sessionIds: readonly string[],
): ReadonlyMap<string, DecisionsRead> {
  const reads = useContext(DecisionsContext)
  const key = [...new Set(sessionIds)].sort().join("\n")
  const asks = useWorkspaceSelector((state) =>
    key
      .split("\n")
      .map((sessionId) =>
        sessionId ? (askKey(selectSession(state, sessionId)?.ask) ?? "") : "",
      )
      .join("\n"),
  )
  const found = useSyncExternalStore(reads?.subscribe ?? unsubscribed, () =>
    reads ? reads.many(key) : noRecords,
  )
  useEffect(() => {
    if (!reads || !key) return
    const asked = asks.split("\n")
    const stops = key
      .split("\n")
      .map((sessionId, at) => reads.watch(sessionId, asked[at] || undefined))
    return () => stops.forEach((stop) => stop())
  }, [reads, key, asks])
  return found
}

const noRecords: ReadonlyMap<string, DecisionsRead> = new Map()

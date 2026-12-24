export interface SourceSeen {
  readonly kind: "nessa" | "github" | "provider"
  readonly availableProvider?: string
  readonly repository?: string
  readonly version: number
  readonly boardRevision?: number
  readonly sync: SourceSync
  readonly fixed?: true
}

export type KnownSource = SourceSeen | "unreadable"

export interface SourceSync {
  readonly state: "off" | "idle" | "syncing"
  readonly lastOutcome?:
    | "complete"
    | "paging"
    | "not_connected"
    | "unauthorized"
    | "not_found"
    | "unreachable"
    | "rate_limited"
    | "too_many_changes"
  readonly lastSyncedAt?: number
}

export const nessaSource: SourceSeen = {
  kind: "nessa",
  version: 0,
  sync: { state: "off" },
}

export function sourceSeen(answer: {
  availableProvider?: string
  boardRevision?: number
  source: { kind: "nessa" | "github" | "provider"; repository?: string }
  sync: {
    state: SourceSync["state"]
    sourceRevision: number
    lastOutcome?: SourceSync["lastOutcome"]
    lastSyncedAtMs?: number
  }
}): SourceSeen {
  const { state, lastOutcome, lastSyncedAtMs: lastSyncedAt } = answer.sync
  return {
    kind: answer.source.kind,
    ...(answer.availableProvider ? { availableProvider: answer.availableProvider } : {}),
    ...(answer.source.kind === "github" && answer.source.repository
      ? { repository: answer.source.repository }
      : {}),
    version: answer.sync.sourceRevision,
    ...(answer.boardRevision === undefined
      ? {}
      : { boardRevision: answer.boardRevision }),
    sync: {
      state,
      ...(lastOutcome === undefined ? {} : { lastOutcome }),
      ...(lastSyncedAt === undefined ? {} : { lastSyncedAt }),
    },
  }
}

export interface FeedSource {
  readonly feed: number
  readonly seen: KnownSource
}

interface SourceHolder {
  readonly feed: number
  readonly phase: string
  readonly source?: FeedSource
}

function sameWord(one: KnownSource, other: KnownSource) {
  return JSON.stringify(one) === JSON.stringify(other)
}

export function sourceArrived<T extends SourceHolder>(
  copy: T,
  at: { feed: number; seen: KnownSource },
): T {
  if (at.feed !== copy.feed) return copy
  if (copy.source?.feed === at.feed && sameWord(copy.source.seen, at.seen)) return copy
  return { ...copy, source: { feed: at.feed, seen: at.seen } }
}

export function currentSource(copy: SourceHolder): KnownSource | undefined {
  if (copy.source?.feed === copy.feed) return copy.source.seen
  return copy.phase === "live" ? "unreadable" : undefined
}

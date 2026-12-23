export interface SourceSeen {
  readonly kind: "nessa" | "github" | "provider"
  readonly availableProvider?: string
  readonly repository?: string
  readonly version: number
  readonly sync: SourceSync
  readonly fixed?: true
}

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
  source: { kind: "nessa" | "github" | "provider"; repository?: string }
  sync: {
    state: SourceSync["state"]
    sourceVersion: number
    lastOutcome?: SourceSync["lastOutcome"]
    lastSyncedAt?: number
  }
}): SourceSeen {
  const { state, lastOutcome, lastSyncedAt } = answer.sync
  return {
    kind: answer.source.kind,
    ...(answer.availableProvider ? { availableProvider: answer.availableProvider } : {}),
    ...(answer.source.kind === "github" && answer.source.repository
      ? { repository: answer.source.repository }
      : {}),
    version: answer.sync.sourceVersion,
    sync: {
      state,
      ...(lastOutcome === undefined ? {} : { lastOutcome }),
      ...(lastSyncedAt === undefined ? {} : { lastSyncedAt }),
    },
  }
}

export interface FeedSource {
  readonly feed: number
  readonly seen: SourceSeen
}

interface SourceHolder {
  readonly feed: number
  readonly phase: string
  readonly source?: FeedSource
}

export function sourceArrived<T extends SourceHolder>(
  copy: T,
  at: { feed: number; seen: SourceSeen },
): T {
  if (at.feed !== copy.feed) return copy
  return { ...copy, source: { feed: at.feed, seen: at.seen } }
}

export function currentSource(copy: SourceHolder): SourceSeen | "unreadable" | undefined {
  if (copy.source?.feed === copy.feed) return copy.source.seen
  return copy.phase === "live" ? "unreadable" : undefined
}

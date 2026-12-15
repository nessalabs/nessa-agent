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
  readonly readSoFar?: number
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
    readSoFar?: number
  }
}): SourceSeen {
  const { state, lastOutcome, lastSyncedAt, readSoFar } = answer.sync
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
      ...(readSoFar === undefined ? {} : { readSoFar }),
    },
  }
}

export type FeedSource =
  | {
      readonly feed: number
      readonly seen?: SourceSeen
      readonly asked: boolean
    }
  | { readonly feed: number; readonly refused: string }

interface SourceHolder {
  readonly feed: number
  readonly source?: FeedSource
}

export function sourceAsked<T extends SourceHolder>(copy: T, at: { feed: number }): T {
  if (at.feed !== copy.feed) return copy
  const held = copy.source?.feed === at.feed ? copy.source : undefined
  const seen = held && "seen" in held ? held.seen : undefined
  return { ...copy, source: { feed: at.feed, ...(seen ? { seen } : {}), asked: true } }
}

export function sourceFrame<T extends SourceHolder>(
  copy: T,
  at: { feed: number; seen: SourceSeen },
): T {
  if (at.feed !== copy.feed) return copy
  return { ...copy, source: { feed: at.feed, seen: at.seen, asked: false } }
}

export function sourceAnswered<T extends SourceHolder>(
  copy: T,
  at: { feed: number; seen: SourceSeen },
): T {
  if (!readStands(copy, at.feed)) return copy
  return { ...copy, source: { feed: at.feed, seen: at.seen, asked: false } }
}

export function sourceRefused<T extends SourceHolder>(
  copy: T,
  at: { feed: number; code: string },
): T {
  if (!readStands(copy, at.feed)) return copy
  return { ...copy, source: { feed: at.feed, refused: at.code } }
}

function readStands(copy: SourceHolder, feed: number): boolean {
  const held = copy.source
  return feed === copy.feed && held?.feed === feed && "asked" in held && held.asked
}

export function currentSource(copy: SourceHolder): SourceSeen | "unreadable" | undefined {
  const held = copy.source
  if (held?.feed !== copy.feed) return undefined
  return "refused" in held ? "unreadable" : held.seen
}

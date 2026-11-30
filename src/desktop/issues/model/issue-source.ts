/**
 * A project's source, held in its copy and good only for the feed it was
 * learnt on (`docs/state/services/desktop/workspace/issues-view.md`).
 *
 * The feed is the order. Every change of source after a subscribe reaches the
 * window as an `issue.sourceChanged` frame on that feed, in order, so:
 *
 * - a frame on the current feed is the latest word;
 * - a read's answer counts only when no frame came after the read was sent,
 *   whatever the versions say (a frame after the ask is at least as new);
 * - anything stamped with another feed is dropped, and a new subscribe makes
 *   the source unknown until the new feed says it again.
 *
 * So nothing compares versions across separate requests, and a source seen
 * on an earlier connection is never taken as current.
 */

/**
 * Where a project takes its issues from: the gateway's whole word on it (the
 * kind, the repository as GitHub last named it, how its syncs stand) and the
 * source version that word was given for. `fixed` marks a gateway with no
 * way to change it.
 */
export interface SourceSeen {
  readonly kind: "nessa" | "github"
  readonly repository?: string
  readonly version: number
  readonly sync: SourceSync
  readonly fixed?: true
}

/** How the source's syncs stand, as the gateway last said. */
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

/** A project that keeps its own issues: what a gateway without sources means. */
export const nessaSource: SourceSeen = {
  kind: "nessa",
  version: 0,
  sync: { state: "off" },
}

/** The source as a gateway answer names it. */
export function sourceSeen(answer: {
  source: { kind: "nessa" | "github"; repository?: string }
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

/** The source as one feed holds it. */
export type FeedSource =
  | {
      readonly feed: number
      readonly seen?: SourceSeen
      /** A read went out and no frame has come since. */
      readonly asked: boolean
    }
  | { readonly feed: number; readonly refused: string }

/** What a copy needs to hold a source: its feed, and the source it holds. */
interface SourceHolder {
  readonly feed: number
  readonly source?: FeedSource
}

/** A read went out on this feed: until a frame comes, its answer may stand. */
export function sourceAsked<T extends SourceHolder>(copy: T, at: { feed: number }): T {
  if (at.feed !== copy.feed) return copy
  const held = copy.source?.feed === at.feed ? copy.source : undefined
  const seen = held && "seen" in held ? held.seen : undefined
  return { ...copy, source: { feed: at.feed, ...(seen ? { seen } : {}), asked: true } }
}

/** This feed's own word: always the latest. */
export function sourceFrame<T extends SourceHolder>(
  copy: T,
  at: { feed: number; seen: SourceSeen },
): T {
  if (at.feed !== copy.feed) return copy
  return { ...copy, source: { feed: at.feed, seen: at.seen, asked: false } }
}

/** A read answered: it stands only if no frame came after it was sent. */
export function sourceAnswered<T extends SourceHolder>(
  copy: T,
  at: { feed: number; seen: SourceSeen },
): T {
  if (!readStands(copy, at.feed)) return copy
  return { ...copy, source: { feed: at.feed, seen: at.seen, asked: false } }
}

/** A read was refused for good: it says so only if nothing newer was heard. */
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

/** The source the current feed holds: undefined until it says, `unreadable` when refused. */
export function currentSource(copy: SourceHolder): SourceSeen | "unreadable" | undefined {
  const held = copy.source
  if (held?.feed !== copy.feed) return undefined
  return "refused" in held ? "unreadable" : held.seen
}

import {
  GithubRefusalCode,
  refusalAmong,
  type ClientGroups,
  type GithubFeedComment,
  type GithubFeedPull,
  type GithubFoundPull,
  type GithubPullFile,
  type GithubAddReactionParams,
  type GithubRefusalCode as GithubRefusal,
} from "@nessa/client/internal"
import {
  fromGatewayFeed,
  withListedIssues,
  type GithubFeedData,
  type ListedIssues,
  type RawFeedIssue,
} from "../model/github-issues-model"
import { itemKey } from "../model/item-key"
import {
  holdsEveryLine,
  joinPullPart,
  type PullFile,
  type PullFiles,
  type PullRead,
} from "../model/pull-changes"
import type { PullAt, PullGuide } from "../model/pull-guide"

export type GithubFeedCalls = {
  readonly issues: Pick<
    ClientGroups["issues"],
    | "getGithubFeed"
    | "listGithubIssues"
    | "getGithubDescription"
    | "getGithubPull"
    | "findGithubPull"
    | "listGithubPullFiles"
    | "listGithubComments"
    | "addGithubComment"
    | "addGithubReaction"
    | "removeGithubReaction"
  >
  readonly sessions: Pick<ClientGroups["sessions"], "getPullGuide">
}

const refusalOf = refusalAmong(GithubRefusalCode)

export type BranchPull =
  | { readonly kind: "none" | "signedOut" }
  | {
      readonly kind: "found"
      readonly pull: Pick<
        GithubFeedPull,
        "number" | "url" | "state" | "review" | "checks"
      > & {
        readonly runs: GithubFeedPull["checkRuns"]
        readonly checksComplete: boolean
        readonly mergeable: GithubFoundPull["mergeable"]
      }
    }

const keepsPullsFrom: ReadonlySet<GithubRefusal> = new Set([
  GithubRefusalCode.InvalidRequest,
  GithubRefusalCode.GithubNotFound,
  GithubRefusalCode.GithubRejected,
  GithubRefusalCode.NotSupported,
  GithubRefusalCode.Forbidden,
])

export async function findPull(
  { issues }: Pick<GithubFeedCalls, "issues">,
  repository: string,
  branch: string,
): Promise<BranchPull> {
  try {
    const { found } = await issues.findGithubPull({ repository, branch })
    if (!found) return { kind: "none" }
    const { number, url, state, review, checks, checkRuns } = found.pull
    const { checksComplete, mergeable } = found
    return {
      kind: "found",
      pull: {
        number,
        url,
        state,
        review,
        checks,
        runs: checkRuns,
        checksComplete,
        mergeable,
      },
    }
  } catch (cause) {
    const refusal = refusalOf(cause)
    if (endsTheSignIn(refusal)) return { kind: "signedOut" }
    if (refusal && keepsPullsFrom.has(refusal)) return { kind: "none" }
    throw cause
  }
}

export type GithubCommentsOutcome =
  | {
      readonly ok: true
      readonly comments: readonly GithubFeedComment[]
      readonly truncated: boolean
    }
  | { readonly ok: false; readonly sentence: string }

export type GithubDescriptionOutcome =
  | { readonly ok: true; readonly description: GithubDescription }
  | { readonly ok: false; readonly sentence: string }

export type GithubAddCommentOutcome =
  | { readonly ok: true; readonly comment: GithubFeedComment }
  | { readonly ok: false; readonly sentence: string }

export type GithubReactOutcome =
  | {
      readonly ok: true
      readonly id: number
      readonly content: string
      readonly created: boolean
    }
  | { readonly ok: false; readonly sentence: string }

export type GithubUnreactOutcome =
  | { readonly ok: true; readonly removed: boolean }
  | { readonly ok: false; readonly sentence: string }

export type GithubFeedOutcome =
  | { readonly ok: true; readonly data: GithubFeedData }
  | {
      readonly ok: false
      readonly kind: "notConnected" | "vaultLocked" | "unavailable"
      readonly sentence: string
    }

export interface GithubCommentsSnapshot {
  readonly comments: readonly GithubFeedComment[]
  readonly truncated: boolean
}

export interface GithubDescription {
  readonly body: string
  readonly truncated: boolean
}

export type GithubPullFilesOutcome =
  | { readonly ok: true; readonly read: PullFiles }
  | { readonly ok: false; readonly sentence: string }

export type GithubPullGuideOutcome =
  | { readonly ok: true; readonly guide: PullGuide }
  | { readonly ok: false; readonly sentence: string }

export interface PullFilesFollower {
  readonly wanted: () => boolean
  readonly onPart: (read: PullFiles) => void
}

export interface GithubFeedGateway {
  peek?(repositories?: readonly string[]): GithubFeedData | undefined
  read(repositories?: readonly string[]): Promise<GithubFeedOutcome>
  peekDescription?(repository: string, number: number): GithubDescription | undefined
  readDescription?(repository: string, number: number): Promise<GithubDescriptionOutcome>
  peekPullFiles?(repository: string, number: number): PullFiles | undefined
  readPullFiles?(
    repository: string,
    number: number,
    follower: PullFilesFollower,
  ): Promise<GithubPullFilesOutcome>
  readPullGuide?(
    repository: string,
    number: number,
    at: PullAt,
  ): Promise<GithubPullGuideOutcome>
  peekComments?(repository: string, number: number): GithubCommentsSnapshot | undefined
  readComments?(repository: string, number: number): Promise<GithubCommentsOutcome>
  addComment?(
    repository: string,
    number: number,
    body: string,
  ): Promise<GithubAddCommentOutcome>
  reactComment?(
    repository: string,
    number: number,
    commentId: number,
    content: GithubAddReactionParams["content"],
  ): Promise<GithubReactOutcome>
  unreactComment?(
    repository: string,
    number: number,
    commentId: number,
    reactionId: number,
  ): Promise<GithubUnreactOutcome>
}

const refusals: Readonly<Partial<Record<GithubRefusal, string>>> = {
  [GithubRefusalCode.VaultLocked]:
    "Unlock Nessa to read your GitHub issues and pull requests.",
  [GithubRefusalCode.NotSupported]: "GitHub sign-in isn’t configured on this gateway.",
  [GithubRefusalCode.GithubNotConnected]:
    "Connect GitHub in Settings to view your issues and pull requests.",
  [GithubRefusalCode.GithubUnreachable]:
    "Couldn’t reach GitHub. Check your connection and try again.",
  [GithubRefusalCode.Forbidden]: "This window isn’t allowed to read GitHub.",
  [GithubRefusalCode.Unauthorized]: "This window isn’t allowed to read GitHub.",
}

const MAX_FEED_CACHE = 10
const MAX_COMMENTS_CACHE = 50
const MAX_LISTED_PARTS = 20
const LISTED_AT_ONCE = 4
const MAX_PULLS_CACHE = 5
const PULL_READS = 3

function feedCacheKey(repositories?: readonly string[]): string {
  if (!repositories || repositories.length === 0) return ""
  return [...repositories]
    .map((r) => r.toLowerCase())
    .sort()
    .join(",")
}

function endsTheSignIn(refusal: GithubRefusal | null | undefined): boolean {
  return (
    refusal === GithubRefusalCode.VaultLocked ||
    refusal === GithubRefusalCode.GithubNotConnected
  )
}

async function listOpenIssues(
  calls: GithubFeedCalls,
  repository: string,
): Promise<ListedIssues> {
  const issues: RawFeedIssue[] = []
  let after: number | undefined
  try {
    for (let part = 0; part < MAX_LISTED_PARTS; part += 1) {
      const answer = await calls.issues.listGithubIssues({
        repository,
        state: "open",
        ...(after === undefined ? {} : { after }),
      })
      issues.push(...answer.items)
      after = answer.next
      if (after === undefined) return { repository, issues, complete: true }
    }
  } catch (cause) {
    if (endsTheSignIn(refusalOf(cause))) throw cause
  }
  return { repository, issues, complete: false }
}

async function listEachOpenIssue(
  calls: GithubFeedCalls,
  repositories: readonly string[],
): Promise<readonly ListedIssues[]> {
  const waiting = [...repositories]
  const listed: ListedIssues[] = []
  const next = async (): Promise<void> => {
    const repository = waiting.shift()
    if (repository === undefined) return
    listed.push(await listOpenIssues(calls, repository))
    return next()
  }
  await Promise.all(Array.from({ length: LISTED_AT_ONCE }, next))
  return listed
}

async function markOf(file: GithubPullFile, head: string): Promise<string> {
  const whole = file.patch !== undefined && !file.patchTruncated
  const said = JSON.stringify([
    file.status,
    file.previousPath ?? null,
    file.additions,
    file.deletions,
    file.patch ?? null,
    whole ? null : head,
  ])
  const digest = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(said))
  return Array.from(new Uint8Array(digest), (byte) =>
    byte.toString(16).padStart(2, "0"),
  ).join("")
}

async function pullFile(file: GithubPullFile, head: string): Promise<PullFile> {
  return { ...file, mark: await markOf(file, head) }
}

const pullMoved = "The pull request kept changing while it was read. Try again."
const pullLeft = "Nobody waited for the code."

type PullAnswer =
  | { readonly state: "read"; readonly read: PullFiles }
  | { readonly state: "left" }
  | { readonly state: "moved" }

async function readPullOnce(
  { issues }: GithubFeedCalls,
  repository: string,
  number: number,
  { wanted, onPart }: PullFilesFollower,
): Promise<PullAnswer> {
  const at = { repository, number }
  const told = await issues.getGithubPull(at)
  const { head } = told
  const { additions, deletions, base } = told.pull
  const lines = { additions, deletions }
  let answer = await issues.listGithubPullFiles(at)
  let read: PullRead<PullFile> = { head, files: [], sure: true }
  const inParts = answer.next !== undefined
  for (;;) {
    const items = await Promise.all(answer.items.map((file) => pullFile(file, head)))
    const part = joinPullPart(read, { ...answer, items })
    if (part.state === "moved") return part
    read = part.read
    if (part.state === "end") break
    if (!wanted()) return { state: "left" }
    if (read.sure) onPart({ head, base, files: read.files, lines, complete: false })
    answer = await issues.listGithubPullFiles({ ...at, after: part.after })
  }
  if (!read.sure || inParts) {
    const now = await issues.getGithubPull(at)
    if (now.head !== head || now.pull.base !== base) return { state: "moved" }
  }
  const { files } = read
  const complete = holdsEveryLine(files, lines)
  return { state: "read", read: { head, base, files, lines, complete } }
}

async function readWholePull(
  calls: GithubFeedCalls,
  repository: string,
  number: number,
  follower: PullFilesFollower,
): Promise<PullAnswer> {
  let answer: PullAnswer = { state: "moved" }
  for (let reads = 0; reads < PULL_READS && answer.state === "moved"; reads += 1)
    answer = await readPullOnce(calls, repository, number, follower)
  return answer
}

function remember<V>(cache: Map<string, V>, key: string, value: V, limit: number) {
  if (cache.has(key)) cache.delete(key)
  cache.set(key, value)
  if (cache.size > limit) {
    const oldest = cache.keys().next().value
    if (oldest !== undefined) cache.delete(oldest)
  }
}

export function githubFeedGateway(options: {
  connected: () => Promise<GithubFeedCalls>
}): GithubFeedGateway {
  const feedCache = new Map<string, GithubFeedData>()
  const commentsCache = new Map<string, GithubCommentsSnapshot>()
  const descriptionCache = new Map<string, GithubDescription>()
  const pullCache = new Map<string, PullFiles>()
  const feedReadSeq = new Map<string, number>()
  const commentsSeq = new Map<string, number>()
  let cacheEpoch = 0
  const bumpCommentsSeq = (key: string): number => {
    const next = (commentsSeq.get(key) ?? 0) + 1
    commentsSeq.set(key, next)
    return next
  }
  const clearCaches = () => {
    cacheEpoch += 1
    feedCache.clear()
    commentsCache.clear()
    descriptionCache.clear()
    pullCache.clear()
    feedReadSeq.clear()
    commentsSeq.clear()
  }

  const errorSentence = (cause: unknown, fallback: string): string => {
    const refusal = refusalOf(cause)
    if (endsTheSignIn(refusal)) clearCaches()
    return (
      (refusal && Object.hasOwn(refusals, refusal) ? refusals[refusal] : undefined) ??
      fallback
    )
  }

  return {
    peek(repositories) {
      return feedCache.get(feedCacheKey(repositories))
    },
    async read(repositories) {
      const key = feedCacheKey(repositories)
      const epoch = cacheEpoch
      const seq = (feedReadSeq.get(key) ?? 0) + 1
      feedReadSeq.set(key, seq)
      try {
        const calls = await options.connected()
        const result = await calls.issues.getGithubFeed(
          repositories && repositories.length > 0
            ? { repositories: [...repositories] }
            : {},
        )
        const listed = await listEachOpenIssue(calls, result.moreIssuesIn)
        const data = fromGatewayFeed(withListedIssues(result, listed))
        if (epoch === cacheEpoch && feedReadSeq.get(key) === seq) {
          remember(feedCache, key, data, MAX_FEED_CACHE)
        }
        return { ok: true, data }
      } catch (cause) {
        const refusal = refusalOf(cause)
        const kind =
          refusal === GithubRefusalCode.VaultLocked
            ? "vaultLocked"
            : refusal === GithubRefusalCode.GithubNotConnected
              ? "notConnected"
              : "unavailable"
        if (endsTheSignIn(refusal)) clearCaches()
        const sentence =
          (refusal && Object.hasOwn(refusals, refusal) ? refusals[refusal] : undefined) ??
          "Couldn’t load GitHub issues and pull requests. Try again."
        return {
          ok: false,
          kind,
          sentence,
        }
      }
    },
    peekDescription(repository, number) {
      return descriptionCache.get(itemKey(repository, number))
    },
    async readDescription(repository, number) {
      const epoch = cacheEpoch
      try {
        const { issues } = await options.connected()
        const { body, truncated } = await issues.getGithubDescription({
          repository,
          number,
        })
        const description = { body, truncated }
        if (epoch === cacheEpoch) {
          remember(
            descriptionCache,
            itemKey(repository, number),
            description,
            MAX_COMMENTS_CACHE,
          )
        }
        return { ok: true, description }
      } catch (cause) {
        return {
          ok: false,
          sentence: errorSentence(cause, "Couldn’t load the description from GitHub."),
        }
      }
    },
    peekPullFiles(repository, number) {
      return pullCache.get(itemKey(repository, number))
    },
    async readPullFiles(repository, number, follower) {
      const epoch = cacheEpoch
      try {
        const answer = await readWholePull(
          await options.connected(),
          repository,
          number,
          follower,
        )
        if (answer.state !== "read")
          return { ok: false, sentence: answer.state === "moved" ? pullMoved : pullLeft }
        if (epoch === cacheEpoch && follower.wanted())
          remember(pullCache, itemKey(repository, number), answer.read, MAX_PULLS_CACHE)
        return { ok: true, read: answer.read }
      } catch (cause) {
        return {
          ok: false,
          sentence: errorSentence(cause, "Couldn’t load the code from GitHub."),
        }
      }
    },
    async readPullGuide(repository, number, at) {
      try {
        const { sessions } = await options.connected()
        const { guide, current } = await sessions.getPullGuide({
          repository,
          number,
          ...at,
        })
        return { ok: true, guide: { guide: guide ?? null, current } }
      } catch (cause) {
        return {
          ok: false,
          sentence: errorSentence(cause, "Couldn’t read this pull request’s guide."),
        }
      }
    },
    peekComments(repository, number) {
      return commentsCache.get(itemKey(repository, number))
    },
    async readComments(repository, number) {
      const key = itemKey(repository, number)
      const epoch = cacheEpoch
      const seq = bumpCommentsSeq(key)
      try {
        const { issues } = await options.connected()
        const result = await issues.listGithubComments({ repository, number })
        const snapshot: GithubCommentsSnapshot = {
          comments: result.items,
          truncated: result.truncated,
        }
        if (epoch === cacheEpoch && commentsSeq.get(key) === seq) {
          remember(commentsCache, key, snapshot, MAX_COMMENTS_CACHE)
        }
        return { ok: true, comments: snapshot.comments, truncated: snapshot.truncated }
      } catch (cause) {
        return {
          ok: false,
          sentence: errorSentence(cause, "Couldn’t load comments from GitHub."),
        }
      }
    },
    async addComment(repository, number, body) {
      const key = itemKey(repository, number)
      const epoch = cacheEpoch
      try {
        const { issues } = await options.connected()
        const result = await issues.addGithubComment({ repository, number, body })
        if (epoch === cacheEpoch) {
          bumpCommentsSeq(key)
          const cached = commentsCache.get(key)
          if (cached) {
            remember(
              commentsCache,
              key,
              {
                comments: cached.comments.some((c) => c.id === result.comment.id)
                  ? cached.comments
                  : [...cached.comments, result.comment],
                truncated: cached.truncated,
              },
              MAX_COMMENTS_CACHE,
            )
          }
        }
        return { ok: true, comment: result.comment }
      } catch (cause) {
        return {
          ok: false,
          sentence: errorSentence(cause, "Couldn’t post comment to GitHub."),
        }
      }
    },
    async reactComment(repository, number, commentId, content) {
      const key = itemKey(repository, number)
      const epoch = cacheEpoch
      try {
        const { issues } = await options.connected()
        const result = await issues.addGithubReaction({
          repository,
          commentId,
          content,
        })
        if (epoch === cacheEpoch && content === "+1" && result.created) {
          bumpCommentsSeq(key)
          const cached = commentsCache.get(key)
          if (cached) {
            remember(
              commentsCache,
              key,
              {
                comments: cached.comments.map((c) =>
                  c.id === commentId ? { ...c, likesCount: (c.likesCount ?? 0) + 1 } : c,
                ),
                truncated: cached.truncated,
              },
              MAX_COMMENTS_CACHE,
            )
          }
        }
        return {
          ok: true,
          id: result.id,
          content: result.content,
          created: result.created,
        }
      } catch (cause) {
        return {
          ok: false,
          sentence: errorSentence(cause, "Couldn’t add reaction on GitHub."),
        }
      }
    },
    async unreactComment(repository, number, commentId, reactionId) {
      const key = itemKey(repository, number)
      const epoch = cacheEpoch
      try {
        const { issues } = await options.connected()
        const result = await issues.removeGithubReaction({
          repository,
          commentId,
          reactionId,
        })
        if (epoch === cacheEpoch) {
          bumpCommentsSeq(key)
          const cached = commentsCache.get(key)
          if (cached) {
            remember(
              commentsCache,
              key,
              {
                comments: cached.comments.map((c) =>
                  c.id === commentId
                    ? { ...c, likesCount: Math.max(0, (c.likesCount ?? 1) - 1) }
                    : c,
                ),
                truncated: cached.truncated,
              },
              MAX_COMMENTS_CACHE,
            )
          }
        }
        return { ok: true, removed: result.removed }
      } catch (cause) {
        return {
          ok: false,
          sentence: errorSentence(cause, "Couldn’t remove reaction on GitHub."),
        }
      }
    },
  }
}

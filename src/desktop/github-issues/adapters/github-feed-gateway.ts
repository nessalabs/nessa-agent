import {
  GithubRefusalCode,
  refusalAmong,
  type ClientGroups,
  type GithubFeedComment,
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

export type GithubFeedCalls = Pick<ClientGroups, "issues">

const refusalOf = refusalAmong(GithubRefusalCode)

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

export interface GithubFeedGateway {
  peek?(repositories?: readonly string[]): GithubFeedData | undefined
  read(repositories?: readonly string[]): Promise<GithubFeedOutcome>
  peekDescription?(repository: string, number: number): GithubDescription | undefined
  readDescription?(repository: string, number: number): Promise<GithubDescriptionOutcome>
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

function feedCacheKey(repositories?: readonly string[]): string {
  if (!repositories || repositories.length === 0) return ""
  return [...repositories]
    .map((r) => r.toLowerCase())
    .sort()
    .join(",")
}

function commentsCacheKey(repository: string, number: number): string {
  return `${repository.toLowerCase()}#${number}`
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
      return descriptionCache.get(commentsCacheKey(repository, number))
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
            commentsCacheKey(repository, number),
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
    peekComments(repository, number) {
      return commentsCache.get(commentsCacheKey(repository, number))
    },
    async readComments(repository, number) {
      const key = commentsCacheKey(repository, number)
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
      const key = commentsCacheKey(repository, number)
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
      const key = commentsCacheKey(repository, number)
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
      const key = commentsCacheKey(repository, number)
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

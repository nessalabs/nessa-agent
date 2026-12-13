import {
  GithubRefusalCode,
  NessaGithubError,
  type GithubApi,
  type GithubFeedComment,
  type GithubRefusalCode as GithubRefusal,
} from "@nessa/client"
import { fromGatewayFeed, type GithubFeedData } from "../model/github-issues-model"

export interface GithubFeedClient {
  readonly github: Pick<GithubApi, "feed" | "comments">
}

export type GithubCommentsOutcome =
  | {
      readonly ok: true
      readonly comments: readonly GithubFeedComment[]
      readonly truncated: boolean
    }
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

export interface GithubFeedGateway {
  peek?(repositories?: readonly string[]): GithubFeedData | undefined
  read(repositories?: readonly string[]): Promise<GithubFeedOutcome>
  peekComments?(repository: string, number: number): GithubCommentsSnapshot | undefined
  readComments?(repository: string, number: number): Promise<GithubCommentsOutcome>
}

const refusals: Readonly<Partial<Record<GithubRefusal, string>>> = {
  [GithubRefusalCode.VaultLocked]:
    "Unlock Nessa to read your GitHub issues and pull requests.",
  [GithubRefusalCode.GithubNotConfigured]:
    "GitHub sign-in isn’t configured on this gateway.",
  [GithubRefusalCode.GithubNotConnected]:
    "Connect GitHub in Settings to view your issues and pull requests.",
  [GithubRefusalCode.GithubUnreachable]:
    "Couldn’t reach GitHub. Check your connection and try again.",
  [GithubRefusalCode.Forbidden]: "This window isn’t allowed to read GitHub.",
  [GithubRefusalCode.Unauthorized]: "This window isn’t allowed to read GitHub.",
}

const MAX_FEED_CACHE = 10
const MAX_COMMENTS_CACHE = 50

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

function remember<V>(cache: Map<string, V>, key: string, value: V, limit: number) {
  if (cache.has(key)) cache.delete(key)
  cache.set(key, value)
  if (cache.size > limit) {
    const oldest = cache.keys().next().value
    if (oldest !== undefined) cache.delete(oldest)
  }
}

export function githubFeedGateway(options: {
  connected: () => Promise<GithubFeedClient>
}): GithubFeedGateway {
  const feedCache = new Map<string, GithubFeedData>()
  const commentsCache = new Map<string, GithubCommentsSnapshot>()
  const clearCaches = () => {
    feedCache.clear()
    commentsCache.clear()
  }

  return {
    peek(repositories) {
      return feedCache.get(feedCacheKey(repositories))
    },
    async read(repositories) {
      const key = feedCacheKey(repositories)
      try {
        const client = await options.connected()
        const result = await client.github.feed(
          repositories && repositories.length > 0
            ? { repositories: [...repositories] }
            : {},
        )
        const data = fromGatewayFeed(result)
        remember(feedCache, key, data, MAX_FEED_CACHE)
        return { ok: true, data }
      } catch (cause) {
        const refusal = cause instanceof NessaGithubError ? cause.refusal : undefined
        const kind =
          refusal === GithubRefusalCode.VaultLocked
            ? "vaultLocked"
            : refusal === GithubRefusalCode.GithubNotConnected
              ? "notConnected"
              : "unavailable"
        if (kind === "vaultLocked" || kind === "notConnected") {
          clearCaches()
        }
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
    peekComments(repository, number) {
      return commentsCache.get(commentsCacheKey(repository, number))
    },
    async readComments(repository, number) {
      const key = commentsCacheKey(repository, number)
      try {
        const client = await options.connected()
        const result = await client.github.comments({ repository, number })
        const snapshot: GithubCommentsSnapshot = {
          comments: result.comments,
          truncated: result.truncated,
        }
        remember(commentsCache, key, snapshot, MAX_COMMENTS_CACHE)
        return { ok: true, comments: snapshot.comments, truncated: snapshot.truncated }
      } catch (cause) {
        const refusal = cause instanceof NessaGithubError ? cause.refusal : undefined
        if (
          refusal === GithubRefusalCode.VaultLocked ||
          refusal === GithubRefusalCode.GithubNotConnected
        ) {
          clearCaches()
        }
        const sentence =
          (refusal && Object.hasOwn(refusals, refusal) ? refusals[refusal] : undefined) ??
          "Couldn’t load comments from GitHub."
        return { ok: false, sentence }
      }
    },
  }
}

import {
  GithubRefusalCode,
  NessaGithubError,
  type GithubApi,
  type GithubFeedComment,
  type GithubFeedResult,
  type GithubPullFile,
  type GithubPullFileTextParams,
  type GithubPullFileTextResult,
  type GithubReactCommentParams,
  type GithubRefusalCode as GithubRefusal,
} from "@nessa/client"
import { fromGatewayFeed, type GithubFeedData } from "../model/github-issues-model"

export interface GithubFeedClient {
  readonly github: Pick<GithubApi, "feed" | "comments"> &
    Partial<
      Pick<
        GithubApi,
        "repositories" | "addComment" | "reactComment" | "pullFiles" | "pullFileText"
      >
    >
}

export type GithubCommentsOutcome =
  | {
      readonly ok: true
      readonly comments: readonly GithubFeedComment[]
      readonly truncated: boolean
    }
  | { readonly ok: false; readonly sentence: string }

export type GithubAddCommentOutcome =
  | { readonly ok: true; readonly comment: GithubFeedComment }
  | { readonly ok: false; readonly sentence: string }

export type GithubReactOutcome =
  | { readonly ok: true; readonly id: number; readonly content: string }
  | { readonly ok: false; readonly sentence: string }

export type GithubPullFilesOutcome =
  | {
      readonly ok: true
      readonly baseSha: string
      readonly headSha: string
      readonly files: readonly GithubPullFile[]
      readonly truncated: boolean
    }
  | { readonly ok: false; readonly sentence: string }

export type GithubPullFileTextOutcome =
  | { readonly ok: true; readonly result: GithubPullFileTextResult }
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
  addComment?(
    repository: string,
    number: number,
    body: string,
  ): Promise<GithubAddCommentOutcome>
  reactComment?(
    repository: string,
    number: number,
    commentId: number,
    content: GithubReactCommentParams["content"],
  ): Promise<GithubReactOutcome>
  readPullFiles?(repository: string, number: number): Promise<GithubPullFilesOutcome>
  readPullFileText?(params: GithubPullFileTextParams): Promise<GithubPullFileTextOutcome>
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
const REPO_BATCH_SIZE = 5
const REPO_BATCH_CONCURRENCY = 2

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

function chunkList<T>(items: readonly T[], size: number): T[][] {
  const chunks: T[][] = []
  for (let i = 0; i < items.length; i += size) {
    chunks.push(items.slice(i, i + size))
  }
  return chunks
}

function mergeFeedResults(results: readonly GithubFeedResult[]): GithubFeedResult {
  let viewerLogin = ""
  const repoSet = new Set<string>()
  const issueMap = new Map<string, GithubFeedResult["issues"][number]>()
  const pullMap = new Map<string, GithubFeedResult["pullRequests"][number]>()
  let truncated = false
  let fetchedAtMs = 0

  for (const res of results) {
    if (!viewerLogin && res.viewerLogin) viewerLogin = res.viewerLogin
    if (res.fetchedAtMs > fetchedAtMs) fetchedAtMs = res.fetchedAtMs
    for (const repo of res.repositories) repoSet.add(repo)
    for (const issue of res.issues) {
      issueMap.set(`${issue.repository.toLowerCase()}#${issue.number}`, issue)
    }
    for (const pull of res.pullRequests) {
      pullMap.set(`${pull.repository.toLowerCase()}#${pull.number}`, pull)
    }
    if (res.truncated) truncated = true
  }

  return {
    viewerLogin,
    repositories: [...repoSet],
    issues: [...issueMap.values()],
    pullRequests: [...pullMap.values()],
    truncated,
    fetchedAtMs,
  }
}

async function readBatchedFeed(
  client: GithubFeedClient,
  repositories?: readonly string[],
): Promise<GithubFeedResult> {
  if (repositories && repositories.length > 0) {
    if (repositories.length <= REPO_BATCH_SIZE) {
      return client.github.feed({ repositories: [...repositories] })
    }
    const batches = chunkList(repositories, REPO_BATCH_SIZE)
    const results: GithubFeedResult[] = []
    for (let i = 0; i < batches.length; i += REPO_BATCH_CONCURRENCY) {
      const slice = batches.slice(i, i + REPO_BATCH_CONCURRENCY)
      const batchResults = await Promise.all(
        slice.map((batch) => client.github.feed({ repositories: batch })),
      )
      results.push(...batchResults)
    }
    return mergeFeedResults(results)
  }

  if (!client.github.repositories) {
    return client.github.feed({})
  }

  const repoList = await client.github.repositories()
  const activeRepos = repoList.repositories
    .filter((repo) => !repo.archived)
    .map((repo) => repo.fullName)

  if (activeRepos.length === 0) {
    return client.github.feed({})
  }

  const batches = chunkList(activeRepos, REPO_BATCH_SIZE)
  const results: GithubFeedResult[] = []
  for (let i = 0; i < batches.length; i += REPO_BATCH_CONCURRENCY) {
    const slice = batches.slice(i, i + REPO_BATCH_CONCURRENCY)
    const batchResults = await Promise.all(
      slice.map((batch) => client.github.feed({ repositories: batch })),
    )
    results.push(...batchResults)
  }
  const merged = mergeFeedResults(results)
  return repoList.complete ? merged : { ...merged, truncated: true }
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

  const errorSentence = (cause: unknown, fallback: string): string => {
    const refusal = cause instanceof NessaGithubError ? cause.refusal : undefined
    if (
      refusal === GithubRefusalCode.VaultLocked ||
      refusal === GithubRefusalCode.GithubNotConnected
    ) {
      clearCaches()
    }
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
      try {
        const client = await options.connected()
        const result = await readBatchedFeed(client, repositories)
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
        return {
          ok: false,
          sentence: errorSentence(cause, "Couldn’t load comments from GitHub."),
        }
      }
    },
    async addComment(repository, number, body) {
      const key = commentsCacheKey(repository, number)
      try {
        const client = await options.connected()
        if (!client.github.addComment) {
          return { ok: false, sentence: "Commenting isn’t available on this gateway." }
        }
        const result = await client.github.addComment({ repository, number, body })
        const cached = commentsCache.get(key)
        if (cached) {
          remember(
            commentsCache,
            key,
            {
              comments: [...cached.comments, result.comment],
              truncated: cached.truncated,
            },
            MAX_COMMENTS_CACHE,
          )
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
      try {
        const client = await options.connected()
        if (!client.github.reactComment) {
          return { ok: false, sentence: "Reactions aren’t available on this gateway." }
        }
        const result = await client.github.reactComment({
          repository,
          commentId,
          content,
        })
        if (content === "+1") {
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
        return { ok: true, id: result.id, content: result.content }
      } catch (cause) {
        return {
          ok: false,
          sentence: errorSentence(cause, "Couldn’t add reaction on GitHub."),
        }
      }
    },
    async readPullFiles(repository, number) {
      try {
        const client = await options.connected()
        if (!client.github.pullFiles) {
          return { ok: false, sentence: "Pull request files aren’t available." }
        }
        const result = await client.github.pullFiles({ repository, number })
        return {
          ok: true,
          baseSha: result.baseSha,
          headSha: result.headSha,
          files: result.files,
          truncated: result.truncated,
        }
      } catch (cause) {
        return {
          ok: false,
          sentence: errorSentence(cause, "Couldn’t load changed files from GitHub."),
        }
      }
    },
    async readPullFileText(params) {
      try {
        const client = await options.connected()
        if (!client.github.pullFileText) {
          return { ok: false, sentence: "File contents aren’t available." }
        }
        const result = await client.github.pullFileText(params)
        return { ok: true, result }
      } catch (cause) {
        return {
          ok: false,
          sentence: errorSentence(cause, "Couldn’t load file contents from GitHub."),
        }
      }
    },
  }
}

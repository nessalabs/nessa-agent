/**
 * The answer of every `github.*` method. Its shape is checked against the
 * product schema where it arrives; this only checks that each part is
 * present exactly in the state that carries it.
 */
import {
  GithubConnectState,
  type GithubAddCommentResult,
  type GithubCommentsResult,
  type GithubConnection,
  type GithubFeedResult,
  type GithubPullFilesResult,
  type GithubPullFileTextResult,
  type GithubReactCommentResult,
  type GithubRepositoriesResult,
} from "../generated/product.js"

function invalid(what: string): never {
  throw new Error(`github response has invalid ${what}`)
}

/** The answer to `github.status`, `github.connect`, `github.cancel` and `github.disconnect`. */
export function githubConnection(value: unknown): GithubConnection {
  const item = value as GithubConnection
  const state = item.state
  const present = (key: keyof GithubConnection) => item[key] !== undefined
  if (present("account") !== (state === GithubConnectState.Connected)) invalid("account")
  if (present("code") !== (state === GithubConnectState.Connecting)) invalid("code")
  if (present("last") && state !== GithubConnectState.SignedOut) invalid("last")
  if (present("unrecorded") && state === GithubConnectState.Connecting)
    invalid("unrecorded")
  const live = item.liveEvents
  if (live && (live.gaps > live.repositories || live.enabled !== live.repositories > 0))
    invalid("liveEvents")
  return item
}

/** The answer to `github.repositories`: the repositories a project can take its issues from. */
export function githubRepositories(value: unknown): GithubRepositoriesResult {
  return value as GithubRepositoriesResult
}

export function githubFeed(value: unknown): GithubFeedResult {
  return value as GithubFeedResult
}

export function githubComments(value: unknown): GithubCommentsResult {
  return value as GithubCommentsResult
}

export function githubAddComment(value: unknown): GithubAddCommentResult {
  return value as GithubAddCommentResult
}

export function githubReactComment(value: unknown): GithubReactCommentResult {
  return value as GithubReactCommentResult
}

export function githubPullFiles(value: unknown): GithubPullFilesResult {
  return value as GithubPullFilesResult
}

export function githubPullFileText(value: unknown): GithubPullFileTextResult {
  return value as GithubPullFileTextResult
}

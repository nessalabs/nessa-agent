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

export interface GithubFeedGateway {
  read(repositories?: readonly string[]): Promise<GithubFeedOutcome>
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

export function githubFeedGateway(options: {
  connected: () => Promise<GithubFeedClient>
}): GithubFeedGateway {
  return {
    async read(repositories) {
      try {
        const client = await options.connected()
        const result = await client.github.feed(
          repositories && repositories.length > 0
            ? { repositories: [...repositories] }
            : {},
        )
        return { ok: true, data: fromGatewayFeed(result) }
      } catch (cause) {
        const refusal = cause instanceof NessaGithubError ? cause.refusal : undefined
        const kind =
          refusal === GithubRefusalCode.VaultLocked
            ? "vaultLocked"
            : refusal === GithubRefusalCode.GithubNotConnected
              ? "notConnected"
              : "unavailable"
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
    async readComments(repository, number) {
      try {
        const client = await options.connected()
        const result = await client.github.comments({ repository, number })
        return { ok: true, comments: result.comments, truncated: result.truncated }
      } catch (cause) {
        const refusal = cause instanceof NessaGithubError ? cause.refusal : undefined
        const sentence =
          (refusal && Object.hasOwn(refusals, refusal) ? refusals[refusal] : undefined) ??
          "Couldn’t load comments from GitHub."
        return { ok: false, sentence }
      }
    },
  }
}

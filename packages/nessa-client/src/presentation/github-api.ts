import { NessaGithubError, type GithubMethod } from "../application/github-error.js"
import type { RpcRequester } from "../application/session-port.js"
import {
  ProductMethod,
  type GithubAddCommentParams,
  type GithubAddCommentResult,
  type GithubCommentsParams,
  type GithubCommentsResult,
  type GithubConnection,
  type GithubFeedParams,
  type GithubFeedResult,
  type GithubPullFilesParams,
  type GithubPullFilesResult,
  type GithubPullFileTextParams,
  type GithubPullFileTextResult,
  type GithubReactCommentParams,
  type GithubReactCommentResult,
  type GithubRepositoriesResult,
} from "../generated/product.js"
import {
  githubAddComment,
  githubComments,
  githubConnection,
  githubFeed,
  githubPullFiles,
  githubPullFileText,
  githubReactComment,
  githubRepositories,
} from "../protocol/github-validate.js"
import { checkedRequests } from "./checked-requests.js"

/**
 * The gateway's GitHub sign-in through the Nessa GitHub App: read it, start
 * it, cancel the one waiting, or forget it. Each answers where the sign-in
 * stands now; none carries the token, which only the agents the gateway
 * opens are given.
 *
 * `connect` answers a code to enter on GitHub; the gateway waits for it on
 * its own, so read `status` again to see it become `connected` or end. Asking
 * to connect again while a code waits answers the same code. Nothing is
 * retried for you.
 */
export type GithubApi = {
  status(): Promise<GithubConnection>
  connect(): Promise<GithubConnection>
  cancel(): Promise<GithubConnection>
  /**
   * Forget the sign-in. GitHub keeps the authorization until the person
   * revokes it there; this gateway stops holding and giving out its token.
   */
  disconnect(): Promise<GithubConnection>
  /** Opt in to the stage relay for the App's selected repositories. Disabling
   * removes this gateway's local inbox. No agent actions are started. */
  liveEvents(enabled: boolean, acceptGaps?: boolean): Promise<GithubConnection>
  /** The repositories a project can take its issues from. Only reads GitHub;
   * refused `github_not_connected` with no sign-in to read with. */
  repositories(): Promise<GithubRepositoriesResult>
  feed(params?: GithubFeedParams): Promise<GithubFeedResult>
  comments(params: GithubCommentsParams): Promise<GithubCommentsResult>
  addComment(params: GithubAddCommentParams): Promise<GithubAddCommentResult>
  reactComment(params: GithubReactCommentParams): Promise<GithubReactCommentResult>
  pullFiles(params: GithubPullFilesParams): Promise<GithubPullFilesResult>
  pullFileText(params: GithubPullFileTextParams): Promise<GithubPullFileTextResult>
}

export function createGithubApi(port: RpcRequester): GithubApi {
  const session = checkedRequests(port)
  async function call(
    method: GithubMethod,
    params: Record<string, unknown> = {},
  ): Promise<GithubConnection> {
    try {
      return githubConnection(await session.request(method, params))
    } catch (cause) {
      throw new NessaGithubError(method, cause)
    }
  }
  return {
    status: () => call(ProductMethod.GithubStatus),
    connect: () => call(ProductMethod.GithubConnect),
    cancel: () => call(ProductMethod.GithubCancel),
    disconnect: () => call(ProductMethod.GithubDisconnect),
    liveEvents: (enabled, acceptGaps = false) =>
      call(ProductMethod.GithubLiveEvents, { enabled, acceptGaps }),
    async repositories() {
      try {
        return githubRepositories(
          await session.request(ProductMethod.GithubRepositories, {}),
        )
      } catch (cause) {
        throw new NessaGithubError(ProductMethod.GithubRepositories, cause)
      }
    },
    async feed(params = {}) {
      try {
        return githubFeed(await session.request(ProductMethod.GithubFeed, params))
      } catch (cause) {
        throw new NessaGithubError(ProductMethod.GithubFeed, cause)
      }
    },
    async comments(params) {
      try {
        return githubComments(await session.request(ProductMethod.GithubComments, params))
      } catch (cause) {
        throw new NessaGithubError(ProductMethod.GithubComments, cause)
      }
    },
    async addComment(params) {
      try {
        return githubAddComment(
          await session.request(ProductMethod.GithubAddComment, params),
        )
      } catch (cause) {
        throw new NessaGithubError(ProductMethod.GithubAddComment, cause)
      }
    },
    async reactComment(params) {
      try {
        return githubReactComment(
          await session.request(ProductMethod.GithubReactComment, params),
        )
      } catch (cause) {
        throw new NessaGithubError(ProductMethod.GithubReactComment, cause)
      }
    },
    async pullFiles(params) {
      try {
        return githubPullFiles(
          await session.request(ProductMethod.GithubPullFiles, params),
        )
      } catch (cause) {
        throw new NessaGithubError(ProductMethod.GithubPullFiles, cause)
      }
    },
    async pullFileText(params) {
      try {
        return githubPullFileText(
          await session.request(ProductMethod.GithubPullFileText, params),
        )
      } catch (cause) {
        throw new NessaGithubError(ProductMethod.GithubPullFileText, cause)
      }
    },
  }
}

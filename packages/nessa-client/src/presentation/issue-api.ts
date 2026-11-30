import type { RpcRequester } from "../application/session-port.js"
import {
  ProductMethod,
  bounds,
  type Issue,
  type IssueCommentParams,
  type IssueCreateParams,
  type IssueEntryAck,
  type IssueHandOffParams,
  type IssueLinkExternalParams,
  type IssueListParams,
  type IssueListResult,
  type IssuePageCursor,
  type IssuePageResult,
  type IssueReadResult,
  type IssueReadTextParams,
  type IssueReadTextResult,
  type IssueSetHelperParams,
  type IssueSetSourceParams,
  type IssueSetStatusParams,
  type IssueSourceResult,
  type IssueSyncResult,
  type IssueUpdateParams,
} from "../generated/product.js"
import {
  issueAnswer,
  issueEntryAck,
  issueList,
  issuePage,
  issueRead,
  issueReadText,
  issueSourceChangedFrame,
} from "../protocol/issue-validate.js"

/**
 * An issue's text bounds, as the product schema publishes them
 * (`x-utf8MaxBytes`): a title, and a description or comment body. The gateway
 * counts UTF-8 bytes once the text is trimmed.
 */
export const issueBounds = {
  titleBytes: bounds.maxIssueTitleBytes,
  textBytes: bounds.maxIssueTextBytes,
} as const

/**
 * A project's issues (`issue.*`). Every write names the version it read and
 * answers the issue as it now stands; an answer that does not come is never
 * sent again for you, because a second hand-off is a second hand-off. Follow
 * a project with `subscriptions.issues` to see what landed.
 *
 * {@link issueRefusal} reads the code a refused call carries.
 */
export interface IssueApi {
  create(params: IssueCreateParams): Promise<Issue>
  list(params?: IssueListParams): Promise<IssueListResult>
  /** One issue, its description, and the newest entries before `before`. */
  read(issue: string, options?: { before?: string }): Promise<IssueReadResult>
  /** One whole text a page cut. */
  readText(params: IssueReadTextParams): Promise<IssueReadTextResult>
  /** A snapshot page of the project an `issues` subscription follows. */
  page(
    subscriptionId: string,
    options?: { cursor?: IssuePageCursor; closedSince?: number },
  ): Promise<IssuePageResult>
  update(params: IssueUpdateParams): Promise<Issue>
  setStatus(params: IssueSetStatusParams): Promise<Issue>
  /** `threadId: null` takes the lead back. */
  handOff(params: IssueHandOffParams): Promise<Issue>
  setHelper(params: IssueSetHelperParams): Promise<Issue>
  comment(params: IssueCommentParams): Promise<IssueEntryAck>
  linkExternal(params: IssueLinkExternalParams): Promise<Issue>
  readSource(projectId: string): Promise<IssueSourceResult>
  setSource(params: IssueSetSourceParams): Promise<IssueSourceResult>
  sync(projectId: string): Promise<IssueSyncResult>
}

/** The same shape the feed's `issue.sourceChanged` carries, checked the same way. */
function sourceResult(value: unknown): IssueSourceResult {
  issueSourceChangedFrame(value)
  return value as IssueSourceResult
}

export function createIssueApi(session: RpcRequester): IssueApi {
  const write = async (method: string, params: object) =>
    issueAnswer(await session.request(method, params))
  return {
    create: async (params) =>
      issueAnswer(await session.request(ProductMethod.IssueCreate, params)),
    list: async (params = {}) =>
      issueList(await session.request(ProductMethod.IssueList, params)),
    read: async (issue, options = {}) =>
      issueRead(
        await session.request(
          ProductMethod.IssueRead,
          options.before === undefined ? { issue } : { issue, before: options.before },
        ),
      ),
    readText: async (params) =>
      issueReadText(await session.request(ProductMethod.IssueReadText, params)),
    page: async (subscriptionId, options = {}) =>
      issuePage(
        await session.request(ProductMethod.IssuePage, {
          subscriptionId,
          ...(options.cursor === undefined ? {} : { cursor: options.cursor }),
          ...(options.closedSince === undefined
            ? {}
            : { closedSince: options.closedSince }),
        }),
      ),
    update: (params) => write(ProductMethod.IssueUpdate, params),
    setStatus: (params) => write(ProductMethod.IssueSetStatus, params),
    handOff: (params) => write(ProductMethod.IssueHandOff, params),
    setHelper: (params) => write(ProductMethod.IssueSetHelper, params),
    comment: async (params) =>
      issueEntryAck(await session.request(ProductMethod.IssueComment, params)),
    linkExternal: (params) => write(ProductMethod.IssueLinkExternal, params),
    readSource: async (projectId) =>
      sourceResult(await session.request(ProductMethod.IssueReadSource, { projectId })),
    setSource: async (params) =>
      sourceResult(await session.request(ProductMethod.IssueSetSource, params)),
    sync: async (projectId) =>
      (await session.request(ProductMethod.IssueSync, { projectId })) as IssueSyncResult,
  }
}

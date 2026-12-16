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
  type IssueGithubRefresh,
  type IssueReadGithubResult,
  type IssueReadResult,
  type IssueReadTextParams,
  type IssueReadTextResult,
  type IssueSetHelperParams,
  type IssueSetSourceParams,
  type IssueSetStatusParams,
  type IssueSourceResult,
  type IssueSyncResult,
  type IssueUpdateParams,
  type WorkOwner,
} from "../generated/product.js"
import {
  issueAnswer,
  issueEntryAck,
  issueList,
  issuePage,
  issueRead,
  issueReadGithub,
  issueReadText,
  issueSourceChangedFrame,
} from "../protocol/issue-validate.js"
import { checkedRequests } from "./checked-requests.js"

export const issueBounds = {
  titleBytes: bounds.maxIssueTitleBytes,
  textBytes: bounds.maxIssueTextBytes,
} as const

export interface IssueApi {
  create(params: IssueCreateParams): Promise<Issue>
  list(params?: IssueListParams): Promise<IssueListResult>
  read(
    issue: string,
    options?: { before?: string; owner?: WorkOwner },
  ): Promise<IssueReadResult>
  readText(params: IssueReadTextParams): Promise<IssueReadTextResult>
  page(
    subscriptionId: string,
    options?: { cursor?: IssuePageCursor; closedSince?: number; parent?: string },
  ): Promise<IssuePageResult>
  update(params: IssueUpdateParams): Promise<Issue>
  setStatus(params: IssueSetStatusParams): Promise<Issue>
  handOff(params: IssueHandOffParams): Promise<Issue>
  setHelper(params: IssueSetHelperParams): Promise<Issue>
  comment(params: IssueCommentParams): Promise<IssueEntryAck>
  linkExternal(params: IssueLinkExternalParams): Promise<Issue>
  readSource(projectId: string): Promise<IssueSourceResult>
  setSource(params: IssueSetSourceParams): Promise<IssueSourceResult>
  sync(projectId: string, providerSourceVersion?: number): Promise<IssueSyncResult>
  readGithub(issue: string, refresh: IssueGithubRefresh): Promise<IssueReadGithubResult>
}

function sourceResult(value: unknown): IssueSourceResult {
  issueSourceChangedFrame(value)
  return value as IssueSourceResult
}

export function createIssueApi(port: RpcRequester): IssueApi {
  const session = checkedRequests(port)
  const write = async (method: string, params: object) =>
    issueAnswer(await session.request(method, params))
  return {
    create: async (params) =>
      issueAnswer(await session.request(ProductMethod.IssueCreate, params)),
    list: async (params = {}) => {
      const request = { ...params }
      return issueList(await session.request(ProductMethod.IssueList, request), request)
    },
    read: async (issue, options = {}) =>
      issueRead(
        await session.request(ProductMethod.IssueRead, {
          issue,
          ...(options.before === undefined ? {} : { before: options.before }),
          ...(options.owner === undefined ? {} : { owner: options.owner }),
        }),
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
          ...(options.parent === undefined ? {} : { parent: options.parent }),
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
    sync: async (projectId, providerSourceVersion) =>
      (await session.request(
        ProductMethod.IssueSync,
        providerSourceVersion === undefined
          ? { projectId }
          : { projectId, providerSourceVersion },
      )) as IssueSyncResult,
    readGithub: async (issue, refresh) =>
      issueReadGithub(
        await session.request(ProductMethod.IssueReadGithub, { issue, refresh }),
      ),
  }
}

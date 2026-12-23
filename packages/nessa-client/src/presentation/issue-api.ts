import type { Follower } from "../application/connection-follows.js"
import type { Following, FollowOptions } from "../application/following.js"
import type { RpcRequester } from "../ports/session-port.js"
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
  type IssueChildrenParams,
  type IssueChildrenResult,
  type IssueFollowed,
  type IssueFollowParams,
  type IssueGithubRefresh,
  type IssueReadGithubResult,
  type IssueReadResult,
  type IssueReadTextParams,
  type IssueReadTextResult,
  type IssueSetHelperParams,
  type IssueSetSourceParams,
  type IssueSetStatusParams,
  type IssueSlotCallParams,
  type IssueSlotCallResult,
  type IssueSlotCloseParams,
  type IssueSlotParams,
  type IssueSlotResult,
  type IssueSourceResult,
  type IssueSyncResult,
  type IssueUpdateParams,
  type WorkOwner,
} from "../generated/product.js"
import {
  issueAnswer,
  issueEntryAck,
  issueFollowed,
  issueRead,
  issueReadGithub,
  issueReadText,
} from "../protocol/issue-validate.js"
import { checkedRequests } from "./checked-requests.js"
import { openIssueSlot, type IssueSlotRead } from "./issue-slots.js"
import { transferCalls } from "./transfers.js"

export const issueBounds = {
  titleBytes: bounds.maxIssueTitleBytes,
  textBytes: bounds.maxIssueTextBytes,
} as const

export type IssuesFollowed = Omit<IssueFollowParams, "followId" | "after">

export interface IssueApi {
  follow(what?: IssuesFollowed, options?: FollowOptions): Following<IssueFollowed>
  create(params: IssueCreateParams): Promise<Issue>
  list(params?: IssueListParams): Promise<IssueListResult>
  read(
    issue: string,
    options?: { before?: string; owner?: WorkOwner },
  ): Promise<IssueReadResult>
  readText(params: IssueReadTextParams): Promise<IssueReadTextResult>
  children(params: IssueChildrenParams): Promise<IssueChildrenResult>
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
  slot(params: IssueSlotParams): Promise<IssueSlotRead>
  slotCall(params: IssueSlotCallParams): Promise<IssueSlotCallResult>
  slotClose(params: IssueSlotCloseParams): Promise<void>
}

export function createIssueApi(port: RpcRequester, follower: Follower): IssueApi {
  const session = checkedRequests(port)
  const write = async (method: string, params: object) =>
    issueAnswer(await session.request(method, params))
  return {
    follow: (what = {}, options) =>
      follower.follow(
        { method: ProductMethod.IssueFollow, params: { ...what }, read: issueFollowed },
        options,
      ),
    create: async (params) =>
      issueAnswer(await session.request(ProductMethod.IssueCreate, params)),
    list: async (params = {}) => {
      const request = { ...params }
      return (await session.request(ProductMethod.IssueList, request)) as IssueListResult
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
    children: async (params) =>
      (await session.request(ProductMethod.IssueChildren, params)) as IssueChildrenResult,
    update: (params) => write(ProductMethod.IssueUpdate, params),
    setStatus: (params) => write(ProductMethod.IssueSetStatus, params),
    handOff: (params) => write(ProductMethod.IssueHandOff, params),
    setHelper: (params) => write(ProductMethod.IssueSetHelper, params),
    comment: async (params) =>
      issueEntryAck(await session.request(ProductMethod.IssueComment, params)),
    linkExternal: (params) => write(ProductMethod.IssueLinkExternal, params),
    readSource: async (projectId) =>
      (await session.request(ProductMethod.IssueReadSource, {
        projectId,
      })) as IssueSourceResult,
    setSource: async (params) =>
      (await session.request(ProductMethod.IssueSetSource, params)) as IssueSourceResult,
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
    slot: (params) =>
      openIssueSlot(
        {
          openSlot: async (asked) =>
            (await session.request(ProductMethod.IssueSlot, asked)) as IssueSlotResult,
          closeSlot: (closed) => session.request(ProductMethod.IssueSlotClose, closed),
          readTransfer: transferCalls(session).readTransfer,
        },
        params,
      ),
    slotCall: async (params) =>
      (await session.request(ProductMethod.IssueSlotCall, params)) as IssueSlotCallResult,
    slotClose: async (params) => {
      await session.request(ProductMethod.IssueSlotClose, params)
    },
  }
}

import { NessaSessionUnavailableError } from "../application/managed-session.js"
import { failedRun } from "../application/failed-run.js"
import { NessaRpcError } from "../application/rpc-error.js"
import type { RequestDeadline, RpcRequester } from "../application/session-port.js"
import {
  PageErrorCode,
  ProductMethod,
  type CloudLimitDetails,
  type PageArtifactResult,
  type PageChangeResult,
  type PageCheckOutParams,
  type PageCloseDraftParams,
  type PageCopyParams,
  type PageDeleteParams,
  type PageDeleteResult,
  type PageFindParams,
  type PageFindResult,
  type PageInviteParams,
  type PageListParams,
  type PageListResult,
  type PagePeopleParams,
  type PagePeopleResult,
  type PagePersonResult,
  type PagePublishDraftParams,
  type PagePublishParams,
  type PageReadParams,
  type PageReleasesParams,
  type PageReleasesResult,
  type PageRemovePersonParams,
  type PageRemovePersonResult,
  type PageReplaceLinkParams,
  type PageRestoreParams,
  type PageRestoreSaveParams,
  type PageRestoreSaveResult,
  type PageResult,
  type PageSavesParams,
  type PageSavesResult,
  type PageSetAccessParams,
  type PageSetLiveParams,
  type PageSetOptionsParams,
  type PageSetRoleParams,
  type PageSetServerUnlockParams,
  type PageStandingParams,
  type PageStandingResult,
  type PageTakeDownParams,
  type PageVisitsParams,
  type PageVisitsResult,
  type PublishingPausedDetails,
} from "../generated/product.js"
import {
  fitsProductShape,
  NessaAnswerShapeError,
  productShape,
} from "../protocol/product-shape.js"
import { checkedRequests } from "./checked-requests.js"

export type PagesApi = {
  list(params?: PageListParams): Promise<PageListResult>
  find(params: PageFindParams): Promise<PageFindResult>
  read(params: PageReadParams): Promise<PageResult>
  standing(params: PageStandingParams): Promise<PageStandingResult>
  releases(params: PageReleasesParams): Promise<PageReleasesResult>
  visits(params: PageVisitsParams): Promise<PageVisitsResult>
  saves(params: PageSavesParams): Promise<PageSavesResult>
  people(params: PagePeopleParams): Promise<PagePeopleResult>
  publish(params: PagePublishParams): Promise<PageChangeResult>
  restore(params: PageRestoreParams): Promise<PageChangeResult>
  setAccess(params: PageSetAccessParams): Promise<PageChangeResult>
  replaceLink(params: PageReplaceLinkParams): Promise<PageChangeResult>
  setOptions(params: PageSetOptionsParams): Promise<PageChangeResult>
  setLive(params: PageSetLiveParams): Promise<PageChangeResult>
  setServerUnlock(params: PageSetServerUnlockParams): Promise<PageChangeResult>
  takeDown(params: PageTakeDownParams): Promise<PageChangeResult>
  delete(params: PageDeleteParams): Promise<PageDeleteResult>
  restoreSave(params: PageRestoreSaveParams): Promise<PageRestoreSaveResult>
  invite(params: PageInviteParams): Promise<PagePersonResult>
  setRole(params: PageSetRoleParams): Promise<PagePersonResult>
  removePerson(params: PageRemovePersonParams): Promise<PageRemovePersonResult>
  publishDraft(params: PagePublishDraftParams): Promise<PageChangeResult>
  closeDraft(params: PageCloseDraftParams): Promise<PageChangeResult>
  copy(params: PageCopyParams): Promise<PageArtifactResult>
  checkOut(params: PageCheckOutParams): Promise<PageArtifactResult>
}

export type PagesFailure = "refused" | "not_sent" | "malformed" | "lost"

export class NessaPagesError extends Error {
  readonly code: string | undefined
  readonly refusal: PageErrorCode | undefined
  readonly failure: PagesFailure

  readonly runId: string | undefined
  readonly limit: CloudLimitDetails | undefined
  readonly pausedForEveryone: boolean | undefined

  constructor(cause: unknown) {
    const code = cause instanceof NessaRpcError ? cause.code : undefined
    const details = cause instanceof NessaRpcError ? cause.details : undefined
    const refusal = Object.values(PageErrorCode).find((entry) => entry === code)
    super(refusal ? `Nessa page refused (${refusal})` : "Nessa page unavailable")
    this.name = "NessaPagesError"
    this.code = code
    this.refusal = refusal
    this.runId = failedRun(cause)
    this.failure = refusal ? "refused" : failureOf(cause)
    this.limit =
      refusal === PageErrorCode.PageLimitReached &&
      fitsProductShape(details, "CloudLimitDetails")
        ? (details as CloudLimitDetails)
        : undefined
    this.pausedForEveryone =
      refusal === PageErrorCode.PublishingPaused &&
      fitsProductShape(details, "PublishingPausedDetails")
        ? (details as PublishingPausedDetails).forEveryone
        : undefined
  }
}

const refusedBeforePages: ReadonlySet<string> = new Set([
  "forbidden",
  "unknown_method",
  "temporarily_unavailable",
])

function failureOf(cause: unknown): PagesFailure {
  if (cause instanceof NessaRpcError && refusedBeforePages.has(cause.code))
    return "refused"
  if (cause instanceof NessaSessionUnavailableError) return "not_sent"
  return cause instanceof NessaAnswerShapeError ? "malformed" : "lost"
}

function longestName(): number {
  const longest = productShape("PageFirst")?.properties?.name?.maxLength
  if (longest === undefined) throw new Error("The schema gives a page's name no limit")
  return longest
}

export const pageBounds = {
  get nameCharacters() {
    return longestName()
  },
}

export const PAGE_FILES_TIMEOUT_MS = 120_000

export function createPagesApi(port: RpcRequester): PagesApi {
  const session = checkedRequests(port)
  const call = async <T>(
    method: string,
    params: object,
    deadline?: RequestDeadline,
  ): Promise<T> => {
    try {
      return (await (deadline
        ? session.request(method, { ...params }, deadline)
        : session.request(method, { ...params }))) as T
    } catch (cause) {
      throw new NessaPagesError(cause)
    }
  }
  const withFiles = { atLeastMs: PAGE_FILES_TIMEOUT_MS }
  return {
    list: (params = {}) => call(ProductMethod.PageList, params),
    find: (params) => call(ProductMethod.PageFind, params),
    read: (params) => call(ProductMethod.PageRead, params),
    standing: (params) => call(ProductMethod.PageStanding, params),
    releases: (params) => call(ProductMethod.PageReleases, params),
    visits: (params) => call(ProductMethod.PageVisits, params),
    saves: (params) => call(ProductMethod.PageSaves, params),
    people: (params) => call(ProductMethod.PagePeople, params),
    publish: (params) => call(ProductMethod.PagePublish, params, withFiles),
    restore: (params) => call(ProductMethod.PageRestore, params),
    setAccess: (params) => call(ProductMethod.PageSetAccess, params, withFiles),
    replaceLink: (params) => call(ProductMethod.PageReplaceLink, params),
    setOptions: (params) => call(ProductMethod.PageSetOptions, params),
    setLive: (params) => call(ProductMethod.PageSetLive, params),
    setServerUnlock: (params) => call(ProductMethod.PageSetServerUnlock, params),
    takeDown: (params) => call(ProductMethod.PageTakeDown, params),
    delete: (params) => call(ProductMethod.PageDelete, params),
    restoreSave: (params) => call(ProductMethod.PageRestoreSave, params),
    invite: (params) => call(ProductMethod.PageInvite, params),
    setRole: (params) => call(ProductMethod.PageSetRole, params),
    removePerson: (params) => call(ProductMethod.PageRemovePerson, params),
    publishDraft: (params) => call(ProductMethod.PagePublishDraft, params, withFiles),
    closeDraft: (params) => call(ProductMethod.PageCloseDraft, params),
    copy: (params) => call(ProductMethod.PageCopy, params, withFiles),
    checkOut: (params) => call(ProductMethod.PageCheckOut, params, withFiles),
  }
}

import type { RpcRequester } from "../application/session-port.js"
import { NessaRpcError } from "../application/rpc-error.js"
import {
  ProductMethod,
  ShareErrorCode,
  type ShareCandidatesResult,
  type ShareChangeResult,
  type ShareChatsResult,
  type ShareGrantParams,
  type ShareListResult,
  type ShareOfferParams,
  type ShareOfferResult,
  type ShareOffersResult,
  type ShareReceivedCursor,
  type ShareReceivedResult,
  type ShareRevokeParams,
  type SharedResourceRef,
} from "../generated/product.js"
import { checkedRequests } from "./checked-requests.js"

/**
 * Sharing a chat or a project with a person or a team of the caller's
 * organization. Only someone in the work's owner shares it, lists its shares
 * or stops one; a share never moves the work. A retried `requestId` answers
 * what the first request did.
 */
export type ShareApi = {
  /** Share, or change the access or end time of a share already held. */
  grant(params: ShareGrantParams): Promise<ShareChangeResult>
  revoke(params: ShareRevokeParams): Promise<ShareChangeResult>
  /** Every share on one piece of work, oldest first. */
  list(resource: SharedResourceRef): Promise<ShareListResult>
  /** What is shared with the caller or a team they are in, a page at a time. */
  received(cursor?: ShareReceivedCursor): Promise<ShareReceivedResult>
  /** The people and teams of the caller's organization, to pick who to share with; with `query`, only those it matches. */
  candidates(query?: string): Promise<ShareCandidatesResult>
  /** The chats of one shared project the caller may read now, newest first. */
  chats(channelId: string): Promise<ShareChatsResult>
  /** Point a person or team at work on the caller's own registered gateway. */
  offer(params: ShareOfferParams): Promise<ShareOfferResult>
  offerRevoke(offerId: string): Promise<void>
  /** Every live offer reaching the caller or a team they are in. */
  offers(): Promise<ShareOffersResult>
  /** Every offer the caller posted and has not withdrawn. */
  sentOffers(): Promise<ShareOffersResult>
}

export function createShareApi(port: RpcRequester): ShareApi {
  const session = checkedRequests(port)
  return {
    grant: async (params) =>
      (await session.request(ProductMethod.ShareGrant, params)) as ShareChangeResult,
    revoke: async (params) =>
      (await session.request(ProductMethod.ShareRevoke, params)) as ShareChangeResult,
    list: async (resource) =>
      (await session.request(ProductMethod.ShareList, { resource })) as ShareListResult,
    received: async (cursor) =>
      (await session.request(
        ProductMethod.ShareReceived,
        cursor ? { cursor } : {},
      )) as ShareReceivedResult,
    candidates: async (query) =>
      (await session.request(
        ProductMethod.ShareCandidates,
        query ? { query } : {},
      )) as ShareCandidatesResult,
    chats: async (channelId) =>
      (await session.request(ProductMethod.ShareChats, {
        channelId,
      })) as ShareChatsResult,
    offer: async (params) =>
      (await session.request(ProductMethod.ShareOffer, params)) as ShareOfferResult,
    offerRevoke: async (offerId) => {
      await session.request(ProductMethod.ShareOfferRevoke, { offerId })
    },
    offers: async () =>
      (await session.request(ProductMethod.ShareOffers, {})) as ShareOffersResult,
    sentOffers: async () =>
      (await session.request(ProductMethod.ShareOffers, {
        sent: true,
      })) as ShareOffersResult,
  }
}

const refusals = new Set<string>(Object.values(ShareErrorCode))

/** The typed reason a share call was refused, when it was one this build knows. */
export function shareRefusal(error: unknown): ShareErrorCode | undefined {
  return error instanceof NessaRpcError && refusals.has(error.code)
    ? (error.code as ShareErrorCode)
    : undefined
}

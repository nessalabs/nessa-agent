import type { Follower } from "../application/connection-follows.js"
import type { Following, FollowOptions } from "../application/following.js"
import type { RpcRequester } from "../ports/session-port.js"
import { checkedChange } from "../protocol/product-shape.js"
import {
  bounds,
  ProductMethod,
  type ArtifactChatsParams,
  type ArtifactChatsResult,
  type ArtifactCommentParams,
  type ArtifactCommentResult,
  type ArtifactCommentsParams,
  type ArtifactCommentsResult,
  type ArtifactDeleteParams,
  type ArtifactFollowed,
  type ArtifactGetParams,
  type ArtifactGetResult,
  type ArtifactLibraryParams,
  type ArtifactLibraryResult,
  type ArtifactLinkParams,
  type ArtifactOpenedParams,
  type ArtifactOpenedResult,
  type ArtifactRepliesParams,
  type ArtifactRepliesResult,
  type ArtifactReplyParams,
  type ArtifactResolveParams,
  type ArtifactSaveParams,
  type ArtifactSaveResult,
  type ArtifactReviseParams,
  type ArtifactVersionsParams,
  type ArtifactVersionsResult,
  type ArtifactWriteResult,
  type ConversationArtifact,
  type LibraryChangeResult,
  maxLibraryPage,
  maxLibraryQueryCharacters,
} from "../generated/product.js"
import { checkedRequests } from "./checked-requests.js"

export const artifactBounds = {
  nameBytes: bounds.maxArtifactNameBytes,
  quoteBytes: bounds.maxArtifactQuoteBytes,
  anchorContextCharacters: bounds.maxArtifactAnchorContextCharacters,
  versions: bounds.maxArtifactVersions,
  commentTextBytes: bounds.maxArtifactCommentTextBytes,
  commentTextPattern: bounds.artifactCommentTextPattern,
  libraryPage: maxLibraryPage,
  libraryQueryCharacters: maxLibraryQueryCharacters,
} as const

export type ArtifactVersionsWhole = Omit<ArtifactVersionsResult, "more">

export type ArtifactsApi = {
  follow(
    artifactId: string,
    options?: Omit<FollowOptions, "after"> & { readonly conversationId?: string },
  ): Following<ArtifactFollowed>
  get(params: ArtifactGetParams): Promise<ArtifactGetResult>
  versions(params: Omit<ArtifactVersionsParams, "after">): Promise<ArtifactVersionsWhole>
  library(params: ArtifactLibraryParams): Promise<ArtifactLibraryResult>
  opened(params: ArtifactOpenedParams): Promise<ArtifactOpenedResult>
  revise(params: ArtifactReviseParams): Promise<ArtifactWriteResult>
  save(params: ArtifactSaveParams): Promise<ArtifactSaveResult>
  comments(params: ArtifactCommentsParams): Promise<ArtifactCommentsResult>
  replies(params: ArtifactRepliesParams): Promise<ArtifactRepliesResult>
  comment(params: ArtifactCommentParams): Promise<ArtifactCommentResult>
  reply(params: ArtifactReplyParams): Promise<ArtifactCommentResult>
  resolve(params: ArtifactResolveParams): Promise<ArtifactCommentResult>
  chats(params: ArtifactChatsParams): Promise<ArtifactChatsResult>
  link(params: ArtifactLinkParams): Promise<LibraryChangeResult>
  unlink(params: ArtifactLinkParams): Promise<LibraryChangeResult>
  delete(params: ArtifactDeleteParams): Promise<LibraryChangeResult>
}

export function createArtifactsApi(port: RpcRequester, follower: Follower): ArtifactsApi {
  const session = checkedRequests(port)
  return {
    follow: (artifactId, { conversationId, ...options } = {}) =>
      follower.follow(
        {
          method: ProductMethod.ArtifactFollow,
          params: { artifactId, ...(conversationId !== undefined && { conversationId }) },
          read: (change) => checkedChange("artifact.follow", change) as ArtifactFollowed,
        },
        options,
      ),
    get: async (params) =>
      (await session.request(ProductMethod.ArtifactGet, params)) as ArtifactGetResult,
    versions: async (params) => {
      const versions: ConversationArtifact[] = []
      for (;;) {
        const after = versions.at(-1)?.version
        const { more, ...page } = (await session.request(ProductMethod.ArtifactVersions, {
          ...params,
          ...(after === undefined ? {} : { after }),
        })) as ArtifactVersionsResult
        versions.push(...page.versions)
        if (!more || page.versions.length === 0) return { ...page, versions }
      }
    },
    library: async (params) =>
      (await session.request(
        ProductMethod.ArtifactLibrary,
        params,
      )) as ArtifactLibraryResult,
    opened: async (params) =>
      (await session.request(
        ProductMethod.ArtifactOpened,
        params,
      )) as ArtifactOpenedResult,
    revise: async (params) =>
      (await session.request(
        ProductMethod.ArtifactRevise,
        params,
      )) as ArtifactWriteResult,
    save: async (params) =>
      (await session.request(ProductMethod.ArtifactSave, params)) as ArtifactSaveResult,
    comments: async (params) =>
      (await session.request(
        ProductMethod.ArtifactComments,
        params,
      )) as ArtifactCommentsResult,
    replies: async (params) =>
      (await session.request(
        ProductMethod.ArtifactReplies,
        params,
      )) as ArtifactRepliesResult,
    comment: async (params) =>
      (await session.request(
        ProductMethod.ArtifactComment,
        params,
      )) as ArtifactCommentResult,
    reply: async (params) =>
      (await session.request(
        ProductMethod.ArtifactReply,
        params,
      )) as ArtifactCommentResult,
    resolve: async (params) =>
      (await session.request(
        ProductMethod.ArtifactResolve,
        params,
      )) as ArtifactCommentResult,
    chats: async (params) =>
      (await session.request(ProductMethod.ArtifactChats, params)) as ArtifactChatsResult,
    link: async (params) =>
      (await session.request(ProductMethod.ArtifactLink, params)) as LibraryChangeResult,
    unlink: async (params) =>
      (await session.request(
        ProductMethod.ArtifactUnlink,
        params,
      )) as LibraryChangeResult,
    delete: async (params) =>
      (await session.request(
        ProductMethod.ArtifactDelete,
        params,
      )) as LibraryChangeResult,
  }
}

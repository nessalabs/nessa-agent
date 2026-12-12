import type { RpcRequester } from "../application/session-port.js"
import {
  bounds,
  ProductMethod,
  type ArtifactCommentParams,
  type ArtifactCommentResult,
  type ArtifactCommentsParams,
  type ArtifactCommentsResult,
  type ArtifactGetParams,
  type ArtifactGetResult,
  type ArtifactLibraryParams,
  type ArtifactLibraryResult,
  type ArtifactRepliesParams,
  type ArtifactRepliesResult,
  type ArtifactReplyParams,
  type ArtifactResolveParams,
  type ArtifactReviseParams,
  type ArtifactVersionsParams,
  type ArtifactVersionsResult,
  type ArtifactWriteResult,
  maxLibraryPage,
} from "../generated/product.js"
import { productShapeSources } from "../generated/product-shapes.js"
import { checkedRequests } from "./checked-requests.js"

export const artifactBounds = {
  quoteBytes: bounds.maxArtifactQuoteBytes,
  anchorContextCharacters: bounds.maxArtifactAnchorContextCharacters,
  versions: bounds.maxArtifactVersions,
  commentTextBytes: bounds.maxArtifactCommentTextBytes,
  commentTextPattern: bounds.artifactCommentTextPattern,
  libraryPage: maxLibraryPage,
  libraryQueryCharacters: libraryQueryCharactersOf(
    productShapeSources.ArtifactLibraryParams,
  ),
} as const

function libraryQueryCharactersOf(schema: string): number {
  const shape = JSON.parse(schema) as { properties: { query: { maxLength: number } } }
  return shape.properties.query.maxLength
}

export type ArtifactsApi = {
  get(params: ArtifactGetParams): Promise<ArtifactGetResult>
  versions(params: ArtifactVersionsParams): Promise<ArtifactVersionsResult>
  library(params: ArtifactLibraryParams): Promise<ArtifactLibraryResult>
  revise(params: ArtifactReviseParams): Promise<ArtifactWriteResult>
  comments(params: ArtifactCommentsParams): Promise<ArtifactCommentsResult>
  replies(params: ArtifactRepliesParams): Promise<ArtifactRepliesResult>
  comment(params: ArtifactCommentParams): Promise<ArtifactCommentResult>
  reply(params: ArtifactReplyParams): Promise<ArtifactCommentResult>
  resolve(params: ArtifactResolveParams): Promise<ArtifactCommentResult>
}

export function createArtifactsApi(port: RpcRequester): ArtifactsApi {
  const session = checkedRequests(port)
  return {
    get: async (params) =>
      (await session.request(ProductMethod.ArtifactGet, params)) as ArtifactGetResult,
    versions: async (params) =>
      (await session.request(
        ProductMethod.ArtifactVersions,
        params,
      )) as ArtifactVersionsResult,
    library: async (params) =>
      (await session.request(
        ProductMethod.ArtifactLibrary,
        params,
      )) as ArtifactLibraryResult,
    revise: async (params) =>
      (await session.request(
        ProductMethod.ArtifactRevise,
        params,
      )) as ArtifactWriteResult,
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
  }
}

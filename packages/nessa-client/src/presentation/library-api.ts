import { failedRun } from "../application/failed-run.js"
import { NessaRpcError } from "../application/rpc-error.js"
import type { RpcRequester } from "../application/session-port.js"
import {
  LibraryErrorCode,
  ProductMethod,
  type ArtifactCreateParams,
  type ArtifactMoveParams,
  type ArtifactPlacement,
  type ArtifactRenameParams,
  type FolderChangeResult,
  type FolderCreateParams,
  type FolderDeleteParams,
  type FolderListParams,
  type FolderListResult,
  type FolderMoveParams,
  type FolderRenameParams,
  type LibraryChangeResult,
} from "../generated/product.js"
import { NessaAnswerShapeError } from "../protocol/product-shape.js"
import { checkedRequests } from "./checked-requests.js"

export type LibraryApi = {
  folders(params: FolderListParams): Promise<FolderListResult>
  createFolder(params: FolderCreateParams): Promise<FolderChangeResult>
  renameFolder(params: FolderRenameParams): Promise<FolderChangeResult>
  moveFolder(params: FolderMoveParams): Promise<FolderChangeResult>
  deleteFolder(params: FolderDeleteParams): Promise<LibraryChangeResult>
  createArtifact(params: ArtifactCreateParams): Promise<ArtifactPlacement>
  renameArtifact(params: ArtifactRenameParams): Promise<ArtifactPlacement>
  moveArtifact(params: ArtifactMoveParams): Promise<ArtifactPlacement>
}

export class NessaLibraryError extends Error {
  readonly refusal: LibraryErrorCode | undefined
  readonly isMalformed: boolean
  readonly runId: string | undefined

  constructor(cause: unknown) {
    const code = cause instanceof NessaRpcError ? cause.code : undefined
    const refusal = Object.values(LibraryErrorCode).find((entry) => entry === code)
    super(refusal ? `Library refused (${refusal})` : "Library unavailable")
    this.name = "NessaLibraryError"
    this.refusal = refusal
    this.isMalformed = cause instanceof NessaAnswerShapeError
    this.runId = failedRun(cause)
  }
}

export function createLibraryApi(port: RpcRequester): LibraryApi {
  const session = checkedRequests(port)
  const call = async <T>(method: string, params: object): Promise<T> => {
    try {
      return (await session.request(method, { ...params })) as T
    } catch (cause) {
      throw new NessaLibraryError(cause)
    }
  }
  return {
    folders: (params) => call(ProductMethod.FolderList, params),
    createFolder: (params) => call(ProductMethod.FolderCreate, params),
    renameFolder: (params) => call(ProductMethod.FolderRename, params),
    moveFolder: (params) => call(ProductMethod.FolderMove, params),
    deleteFolder: (params) => call(ProductMethod.FolderDelete, params),
    createArtifact: (params) => call(ProductMethod.ArtifactCreate, params),
    renameArtifact: (params) => call(ProductMethod.ArtifactRename, params),
    moveArtifact: (params) => call(ProductMethod.ArtifactMove, params),
  }
}

import { failedRun } from "../application/failed-run.js"
import { NessaRpcError } from "../application/rpc-error.js"
import type { RpcRequester } from "../application/session-port.js"
import {
  CopiesErrorCode,
  ProductMethod,
  type CopiesChangeResult,
  type CopiesComputersResult,
  type CopiesFindResult,
  type CopiesListParams,
  type CopiesListResult,
  type CopiesReadParams,
  type CopiesReadResult,
  type CopiesSetArtifactParams,
  type CopiesSetParams,
  type CopiesStatus,
} from "../generated/product.js"
import { NessaAnswerShapeError, productShape } from "../protocol/product-shape.js"
import { checkedRequests } from "./checked-requests.js"

export type CopiesApi = {
  status(): Promise<CopiesStatus>
  set(params: CopiesSetParams): Promise<CopiesChangeResult>
  setArtifact(params: CopiesSetArtifactParams): Promise<CopiesChangeResult>
  computers(cursor?: string): Promise<CopiesComputersResult>
  list(params: CopiesListParams): Promise<CopiesListResult>
  find(artifactIds: readonly string[]): Promise<CopiesFindResult>
  read(params: CopiesReadParams): Promise<CopiesReadResult>
}

export class NessaCopiesError extends Error {
  readonly code: string | undefined
  readonly refusal: CopiesErrorCode | undefined
  readonly isMalformed: boolean

  readonly runId: string | undefined

  constructor(cause: unknown) {
    const code = cause instanceof NessaRpcError ? cause.code : undefined
    const refusal = Object.values(CopiesErrorCode).find((entry) => entry === code)
    super(refusal ? `Copies refused (${refusal})` : "Copies unavailable")
    this.name = "NessaCopiesError"
    this.code = code
    this.refusal = refusal
    this.runId = failedRun(cause)
    this.isMalformed = cause instanceof NessaAnswerShapeError
  }
}

function mostFoundAtOnce(): number {
  const most = productShape("CopiesFindParams")?.properties?.artifactIds?.maxItems
  if (most === undefined) throw new Error("The schema gives copies.find no limit")
  return most
}

export const copiesBounds = {
  get foundAtOnce() {
    return mostFoundAtOnce()
  },
}

export function createCopiesApi(port: RpcRequester): CopiesApi {
  const session = checkedRequests(port)
  const call = async <T>(method: string, params: object): Promise<T> => {
    try {
      return (await session.request(method, { ...params })) as T
    } catch (cause) {
      throw new NessaCopiesError(cause)
    }
  }
  return {
    status: () => call(ProductMethod.CopiesStatus, {}),
    set: (params) => call(ProductMethod.CopiesSet, params),
    setArtifact: (params) => call(ProductMethod.CopiesSetArtifact, params),
    computers: (cursor) =>
      call(ProductMethod.CopiesComputers, cursor === undefined ? {} : { cursor }),
    list: (params) => call(ProductMethod.CopiesList, params),
    find: (artifactIds) => call(ProductMethod.CopiesFind, { artifactIds }),
    read: (params) => call(ProductMethod.CopiesRead, params),
  }
}

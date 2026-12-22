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
import { checkedRequests } from "./checked-requests.js"

export type CopiesApi = {
  /** Read how far this computer's copies are. */
  status(): Promise<CopiesStatus>
  /** Turn this computer's copies on or off. Off deletes them from Nessa Cloud. */
  set(params: CopiesSetParams): Promise<CopiesChangeResult>
  /** Keep one artifact only on this computer, or copy it again. */
  setArtifact(params: CopiesSetArtifactParams): Promise<CopiesChangeResult>
  /** List the computers whose copies the account can read. */
  computers(cursor?: string): Promise<CopiesComputersResult>
  /** List one computer's copies. */
  list(params: CopiesListParams): Promise<CopiesListResult>
  /** Ask which of up to 100 artifacts have a copy. */
  find(artifactIds: readonly string[]): Promise<CopiesFindResult>
  /** Read one range of a copy, opened and checked by the gateway. */
  read(params: CopiesReadParams): Promise<CopiesReadResult>
}

export class NessaCopiesError extends Error {
  readonly refusal: CopiesErrorCode | undefined

  constructor(cause: unknown) {
    const code = cause instanceof NessaRpcError ? cause.code : undefined
    const refusal = Object.values(CopiesErrorCode).find((entry) => entry === code)
    super(refusal ? `Copies refused (${refusal})` : "Copies unavailable")
    this.name = "NessaCopiesError"
    this.refusal = refusal
  }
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

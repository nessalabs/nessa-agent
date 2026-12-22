import { NessaRpcError } from "../application/rpc-error.js"
import type { RpcRequester } from "../application/session-port.js"
import {
  AccountKeyErrorCode,
  ProductMethod,
  type AccountKeyApprovalsResult,
  type AccountKeyApproveParams,
  type AccountKeyChangeResult,
  type AccountKeyConfirmParams,
  type AccountKeyDenyParams,
  type AccountKeyDevicesResult,
  type AccountKeyRecoverParams,
  type AccountKeyRemoveDeviceParams,
  type AccountKeyRequestParams,
  type AccountKeySetServerAccessParams,
  type AccountKeyStatus,
} from "../generated/product.js"
import { checkedRequests } from "./checked-requests.js"

export type AccountKeyApi = {
  /** Read where this device stands. It never answers the key. */
  status(): Promise<AccountKeyStatus>
  /** Make the person's first account key. Needs a recovery code on the vault. */
  create(params: AccountKeyRequestParams): Promise<AccountKeyChangeResult>
  /** Ask the person's other devices to let this one in. */
  requestApproval(params: AccountKeyRequestParams): Promise<AccountKeyChangeResult>
  /** Say here that both devices show the same number. */
  confirmRequest(params: AccountKeyConfirmParams): Promise<AccountKeyChangeResult>
  /** Stop asking to be let in. */
  cancelRequest(params: AccountKeyRequestParams): Promise<AccountKeyChangeResult>
  /** List devices that ask to be let in, once their number can be shown. */
  approvals(cursor?: string): Promise<AccountKeyApprovalsResult>
  /** Let a device in with the number it shows. */
  approve(params: AccountKeyApproveParams): Promise<AccountKeyChangeResult>
  /** Turn a device away. */
  deny(params: AccountKeyDenyParams): Promise<AccountKeyChangeResult>
  /** Get the key back with the person's recovery code. */
  recover(params: AccountKeyRecoverParams): Promise<AccountKeyChangeResult>
  /** List the devices that hold the key. */
  devices(cursor?: string): Promise<AccountKeyDevicesResult>
  /** Take the key from a device and replace it. */
  removeDevice(params: AccountKeyRemoveDeviceParams): Promise<AccountKeyChangeResult>
  /** Choose whether Nessa's servers can open the person's things. */
  setServerAccess(
    params: AccountKeySetServerAccessParams,
  ): Promise<AccountKeyChangeResult>
}

export class NessaAccountKeyError extends Error {
  readonly refusal: AccountKeyErrorCode | undefined

  constructor(cause: unknown) {
    const code = cause instanceof NessaRpcError ? cause.code : undefined
    const refusal = Object.values(AccountKeyErrorCode).find((entry) => entry === code)
    super(refusal ? `Account key refused (${refusal})` : "Account key unavailable")
    this.name = "NessaAccountKeyError"
    this.refusal = refusal
  }
}

export function createAccountKeyApi(port: RpcRequester): AccountKeyApi {
  const session = checkedRequests(port)
  const call = async <T>(method: string, params: object): Promise<T> => {
    try {
      return (await session.request(method, { ...params })) as T
    } catch (cause) {
      throw new NessaAccountKeyError(cause)
    }
  }
  const from = (cursor?: string) => (cursor === undefined ? {} : { cursor })
  return {
    status: () => call(ProductMethod.AccountKeyStatus, {}),
    create: (params) => call(ProductMethod.AccountKeyCreate, params),
    requestApproval: (params) => call(ProductMethod.AccountKeyRequestApproval, params),
    confirmRequest: (params) => call(ProductMethod.AccountKeyConfirmRequest, params),
    cancelRequest: (params) => call(ProductMethod.AccountKeyCancelRequest, params),
    approvals: (cursor) => call(ProductMethod.AccountKeyApprovals, from(cursor)),
    approve: (params) => call(ProductMethod.AccountKeyApprove, params),
    deny: (params) => call(ProductMethod.AccountKeyDeny, params),
    recover: (params) => call(ProductMethod.AccountKeyRecover, params),
    devices: (cursor) => call(ProductMethod.AccountKeyDevices, from(cursor)),
    removeDevice: (params) => call(ProductMethod.AccountKeyRemoveDevice, params),
    setServerAccess: (params) => call(ProductMethod.AccountKeySetServerAccess, params),
  }
}

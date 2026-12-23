import { failedRun } from "../application/failed-run.js"
import { NessaRpcError } from "../application/rpc-error.js"
import type { RpcRequester } from "../application/session-port.js"
import {
  AccountKeyErrorCode,
  ProductMethod,
  type AccountKeyAcceptReplacedParams,
  type AccountKeyApprovalsResult,
  type AccountKeyApproveParams,
  type AccountKeyChangeResult,
  type AccountKeyConfirmParams,
  type AccountKeyDenyParams,
  type AccountKeyDevicesResult,
  type AccountKeyRecoverParams,
  type AccountKeyRemoveDeviceParams,
  type AccountKeyReplaceCodeParams,
  type AccountKeyRequestParams,
  type AccountKeySetServerAccessParams,
  type AccountKeySignOutDeviceParams,
  type AccountKeyStatus,
} from "../generated/product.js"
import { checkedRequests } from "./checked-requests.js"

export type AccountKeyApi = {
  status(): Promise<AccountKeyStatus>
  create(params: AccountKeyRequestParams): Promise<AccountKeyChangeResult>
  requestApproval(params: AccountKeyRequestParams): Promise<AccountKeyChangeResult>
  confirmRequest(params: AccountKeyConfirmParams): Promise<AccountKeyChangeResult>
  cancelRequest(params: AccountKeyRequestParams): Promise<AccountKeyChangeResult>
  approvals(cursor?: string): Promise<AccountKeyApprovalsResult>
  approve(params: AccountKeyApproveParams): Promise<AccountKeyChangeResult>
  deny(params: AccountKeyDenyParams): Promise<AccountKeyChangeResult>
  recover(params: AccountKeyRecoverParams): Promise<AccountKeyChangeResult>
  devices(cursor?: string): Promise<AccountKeyDevicesResult>
  removeDevice(params: AccountKeyRemoveDeviceParams): Promise<AccountKeyChangeResult>
  signOutDevice(params: AccountKeySignOutDeviceParams): Promise<AccountKeyChangeResult>
  replaceCode(params: AccountKeyReplaceCodeParams): Promise<AccountKeyChangeResult>
  acceptReplaced(params: AccountKeyAcceptReplacedParams): Promise<AccountKeyChangeResult>
  setServerAccess(
    params: AccountKeySetServerAccessParams,
  ): Promise<AccountKeyChangeResult>
}

export class NessaAccountKeyError extends Error {
  readonly code: string | undefined
  readonly refusal: AccountKeyErrorCode | undefined

  readonly runId: string | undefined

  constructor(cause: unknown) {
    const code = cause instanceof NessaRpcError ? cause.code : undefined
    const refusal = Object.values(AccountKeyErrorCode).find((entry) => entry === code)
    super(refusal ? `Account key refused (${refusal})` : "Account key unavailable")
    this.name = "NessaAccountKeyError"
    this.code = code
    this.refusal = refusal
    this.runId = failedRun(cause)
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
    signOutDevice: (params) => call(ProductMethod.AccountKeySignOutDevice, params),
    replaceCode: (params) => call(ProductMethod.AccountKeyReplaceCode, params),
    acceptReplaced: (params) => call(ProductMethod.AccountKeyAcceptReplaced, params),
    setServerAccess: (params) => call(ProductMethod.AccountKeySetServerAccess, params),
  }
}

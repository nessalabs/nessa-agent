import { NessaRpcError } from "../ports/rpc-error.js"
import type { RpcRequester } from "../ports/session-port.js"
import {
  ProductMethod,
  BoatErrorCode,
  type BoatSaveParams,
  type BoatStatus,
} from "../generated/product.js"
import { checkedRequests } from "./checked-requests.js"

/** The saved infrastructure connection. Status never contains a token. */
export type BoatApi = {
  /** Read saved configuration. Connected attests account validation at save time,
   * not a live model turn. A locked vault prevents reading its entry. */
  status(): Promise<BoatStatus>
  /** Validate and encrypt a user-owned Boat connection. Keep the token transient.
   * Calls are never replayed; after an uncertain outcome, read status. */
  save(params: BoatSaveParams): Promise<BoatStatus>
  /** Begin Sign in with Boat, ending any earlier one. The answer's
   * `signIn.url` is the Boat page to open in the person's browser; the
   * gateway waits on this machine for Boat to send the browser back, then
   * saves the connection. Read status to follow it. */
  signIn(): Promise<BoatStatus>
  /** Stop waiting for a sign-in. Nothing is saved. */
  cancelSignIn(): Promise<BoatStatus>
  /** Forget this connection. Existing remote credentials/VMs are not revoked or
   * deleted by this command. Read status after an uncertain response. */
  disconnect(): Promise<BoatStatus>
}
/** Redacted Boat setup failure. Provider diagnostics and secret parameters are discarded. */
export class NessaBoatError extends Error {
  /** A recognized gateway refusal, or undefined for an unclassified failure. */
  readonly refusal: BoatErrorCode | undefined
  constructor(cause: unknown) {
    const code = cause instanceof NessaRpcError ? cause.code : undefined
    const refusal = Object.values(BoatErrorCode).find((value) => value === code)
    super(refusal ? `Boat operation refused (${refusal})` : "Boat unavailable")
    this.name = "NessaBoatError"
    this.refusal = refusal
  }
}
export function createBoatApi(port: RpcRequester): BoatApi {
  const session = checkedRequests(port)
  const call = async <T = BoatStatus>(
    method: string,
    params: Record<string, unknown>,
  ): Promise<T> => {
    try {
      return (await session.request(method, params)) as T
    } catch (cause) {
      throw new NessaBoatError(cause)
    }
  }
  return {
    status: () => call(ProductMethod.BoatStatus, {}),
    save: (params) => call(ProductMethod.BoatSave, { ...params }),
    signIn: () => call(ProductMethod.BoatSignIn, {}),
    cancelSignIn: () => call(ProductMethod.BoatCancelSignIn, {}),
    disconnect: () => call(ProductMethod.BoatDisconnect, {}),
  }
}

import { NessaRpcError } from "../application/rpc-error.js"
import type { RpcRequester } from "../application/session-port.js"
import {
  ProductMethod,
  BoatErrorCode,
  type BoatSaveParams,
  type BoatSignInState,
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
/** What the schema cannot say about a status: connection facts only while
 * connected, a login only from a sign-in, and a sign-in link a browser opens. */
function boatStatus(value: unknown): BoatStatus {
  const status = value as BoatStatus
  const connected = status.state === "connected"
  if (
    connected !== Boolean(status.environment) ||
    connected !== Boolean(status.image) ||
    status.login === "" ||
    (!connected && (status.via !== undefined || status.login !== undefined)) ||
    (status.login !== undefined && status.via !== "signIn") ||
    (status.signIn !== undefined && !boatSignIn(status.signIn))
  )
    throw new TypeError("Invalid Boat status")
  return status
}
function boatSignIn(signIn: BoatSignInState): boolean {
  if (signIn.state === "failed") return Boolean(signIn.cause) && signIn.url === undefined
  const url = signIn.url ?? ""
  const parsed = URL.canParse(url) ? new URL(url) : null
  return (
    signIn.cause === undefined &&
    parsed !== null &&
    (parsed.protocol === "https:" || parsed.protocol === "http:")
  )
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
  const call = async <T>(
    method: string,
    params: Record<string, unknown>,
    decode: (value: unknown) => T,
  ): Promise<T> => {
    try {
      return decode(await session.request(method, params))
    } catch (cause) {
      throw new NessaBoatError(cause)
    }
  }
  return {
    status: () => call(ProductMethod.BoatStatus, {}, boatStatus),
    save: (params) => call(ProductMethod.BoatSave, { ...params }, boatStatus),
    signIn: () => call(ProductMethod.BoatSignIn, {}, boatStatus),
    cancelSignIn: () => call(ProductMethod.BoatCancelSignIn, {}, boatStatus),
    disconnect: () => call(ProductMethod.BoatDisconnect, {}, boatStatus),
  }
}

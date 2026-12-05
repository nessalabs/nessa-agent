import { ProductMethod, type ProductSessionReady } from "../protocol/product-types.js"
import { assertProductSessionReady } from "../protocol/validate.js"
import type { RpcRequester } from "../application/session-port.js"
import { checkedRequests } from "./checked-requests.js"

/** Current authenticated identity and credential restrictions. This is a snapshot. */
export type AuthApi = {
  /** Query auth.session for current identity and credential restrictions. Requires a connected product session; this snapshot is not a lasting authorization decision. */
  session: () => Promise<ProductSessionReady>
  /**
   * Renew a hosted sign-in with a fresh identity token for the same person,
   * without reconnecting (session.refresh). The answer's expiresAt is the new
   * token's expiry. Send only a token issued for this gateway.
   */
  refresh: (identityToken: string) => Promise<ProductSessionReady>
}

export function createAuthApi(port: RpcRequester): AuthApi {
  const session = checkedRequests(port)
  return {
    session: async () =>
      assertProductSessionReady(await session.request(ProductMethod.AuthSession, {})),
    refresh: async (identityToken) =>
      assertProductSessionReady(
        await session.request(ProductMethod.SessionRefresh, { identityToken }),
      ),
  }
}

import type { RpcRequester } from "../application/session-port.js"
import { ProductMethod } from "../generated/product.js"
import { checkedRequests } from "./checked-requests.js"

/** One short-lived ticket for a native preview control connection to this gateway. */
export function createPreviewApi(port: RpcRequester) {
  const session = checkedRequests(port)
  return {
    async open(conversationId: string, port: number): Promise<string> {
      const value = await session.request(ProductMethod.PreviewOpen, {
        conversationId,
        port,
      })
      if (
        typeof value !== "object" ||
        value === null ||
        !Object.hasOwn(value, "ticket") ||
        !("ticket" in value) ||
        typeof value.ticket !== "string" ||
        !/^[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}$/.test(value.ticket)
      ) {
        throw new Error("Invalid gateway preview ticket")
      }
      return value.ticket
    },
  }
}

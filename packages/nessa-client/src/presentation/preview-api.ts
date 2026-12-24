import type { RpcRequester } from "../ports/session-port.js"
import { ProductMethod, type PreviewOpenResult } from "../generated/product.js"
import { checkedRequests } from "./checked-requests.js"

/** One short-lived ticket for a native preview control connection to this gateway. */
export function createPreviewApi(port: RpcRequester) {
  const session = checkedRequests(port)
  return {
    async open(conversationId: string, port: number): Promise<string> {
      const { ticket } = (await session.request(ProductMethod.PreviewOpen, {
        conversationId,
        port,
      })) as PreviewOpenResult
      return ticket
    },
  }
}

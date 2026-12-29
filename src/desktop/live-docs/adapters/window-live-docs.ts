import type { LiveDocs } from "../application/ports"
import { binaryWsDocsConnection, type BinaryWsEndpoint } from "./gateway/binary-ws-docs"
import { docsConnection, type DocClient } from "./gateway/gateway-docs"
import { gatewayLiveDocs, type LiveDocsOptions } from "./gateway/live-docs"
import { windowKeeping, windowOutboxes } from "./window-storage"

export function windowLiveDocs({
  client,
  binaryWs,
  ...options
}: Omit<LiveDocsOptions, "client" | "keeping" | "merge" | "words" | "outboxes"> & {
  readonly client: (gatewayId: string) => Promise<DocClient>
  readonly binaryWs?: (gatewayId: string) => Promise<BinaryWsEndpoint | undefined>
}): LiveDocs {
  return gatewayLiveDocs({
    ...options,
    client: async (gatewayId) => {
      const control = await client(gatewayId)
      const endpoint = await binaryWs?.(gatewayId)
      if (endpoint) {
        return binaryWsDocsConnection({
          control,
          url: endpoint.url,
          ...(endpoint.ticket !== undefined ? { ticket: endpoint.ticket } : {}),
        })
      }
      return docsConnection(control)
    },
    ...(typeof indexedDB === "undefined"
      ? {}
      : { keeping: windowKeeping(options.after) }),
    merge: async (updates) => (await import("yjs")).mergeUpdates(updates),
    words: async (updates) => (await import("./yjs/typed-words")).typedWords(updates),
    outboxes: windowOutboxes(options.after),
  })
}

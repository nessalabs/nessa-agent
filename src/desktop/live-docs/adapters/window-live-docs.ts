import type { LiveDocs } from "../application/ports"
import { docsConnection, type DocClient } from "./gateway/gateway-docs"
import { gatewayLiveDocs, type LiveDocsOptions } from "./gateway/live-docs"
import { windowKeeping, windowOutboxes } from "./window-storage"

export function windowLiveDocs({
  client,
  ...options
}: Omit<LiveDocsOptions, "client" | "keeping" | "merge" | "words" | "outboxes"> & {
  readonly client: (gatewayId: string) => Promise<DocClient>
}): LiveDocs {
  return gatewayLiveDocs({
    ...options,
    client: async (gatewayId) => docsConnection(await client(gatewayId)),
    ...(typeof indexedDB === "undefined"
      ? {}
      : { keeping: windowKeeping(options.after) }),
    merge: async (updates) => (await import("yjs")).mergeUpdates(updates),
    words: async (updates) => (await import("./yjs/typed-words")).typedWords(updates),
    outboxes: windowOutboxes(options.after),
  })
}

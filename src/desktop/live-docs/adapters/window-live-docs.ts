import type { LiveDocs } from "../application/ports"
import { gatewayLiveDocs, type LiveDocsOptions } from "./gateway/live-docs"
import { windowKeeping, windowOutboxes } from "./window-storage"

export function windowLiveDocs(
  options: Omit<LiveDocsOptions, "keeping" | "merge" | "words" | "outboxes">,
): LiveDocs {
  return gatewayLiveDocs({
    ...options,
    ...(typeof indexedDB === "undefined"
      ? {}
      : { keeping: windowKeeping(options.after) }),
    merge: async (updates) => (await import("yjs")).mergeUpdates(updates),
    words: async (updates) => (await import("./yjs/typed-words")).typedWords(updates),
    outboxes: windowOutboxes(options.after),
  })
}

import {
  copies,
  indexedDbOutboxStore,
  outboxes,
  webLockMakers,
  type Outboxes,
} from "@nessalabs/nessa-sync-web"
import { personKey } from "../../../host"
import type { Keeping } from "../application/kept"
import { hostPersonKeys } from "./host/person-keys"
import { indexedDbKeptDocs } from "./storage/kept-docs"

export function windowKeeping(
  after: (ms: number, run: () => void) => () => void,
): Keeping {
  return {
    keys: hostPersonKeys(personKey, after),
    docs: indexedDbKeptDocs(),
    copies: copies({ store: indexedDbOutboxStore(), after }),
    merge: async () => {
      const { mergeUpdates } = await import("yjs")
      return (pieces) => mergeUpdates([...pieces])
    },
  }
}

export function windowOutboxes(
  after: (ms: number, run: () => void) => () => void,
): Outboxes {
  const boxes = outboxes({
    store: indexedDbOutboxStore(),
    makers: webLockMakers(),
    after,
  })
  return typeof indexedDB === "undefined" ? { ...boxes, left: async () => [] } : boxes
}

import {
  indexedDbOutboxStore,
  outboxes,
  webLockMakers,
  type Outboxes,
} from "@nessalabs/nessa-sync-web"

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

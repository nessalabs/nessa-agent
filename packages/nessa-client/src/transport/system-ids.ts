import type { Ids } from "../ports/ids.js"
import { RUN_ID_BYTES, runIdFrom } from "../protocol/run-id.js"

export const systemIds: Ids = {
  requestId: () => globalThis.crypto.randomUUID(),
  runId: () => runIdFrom(globalThis.crypto.getRandomValues(new Uint8Array(RUN_ID_BYTES))),
}

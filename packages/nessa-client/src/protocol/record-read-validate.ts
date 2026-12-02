import { canonicalBase64 } from "./passive-read-validate.js"
import { fitsProductShape } from "./product-shape.js"
import { bounds } from "../generated/product.js"
import type {
  ConversationRecordsHeadResult,
  RecordPageRequest,
  RecordScope,
  RecordWireRecord,
} from "../generated/product.js"

const UTF8 = new TextEncoder()

export function validRecordReceiverId(value: unknown): value is string {
  return typeof value === "string" && UTF8.encode(value).length <= bounds.maxSyncIdBytes
}

export function validRecordScope(value: unknown): value is RecordScope {
  return fitsProductShape(value, "RecordScope")
}

export function validRecordPageRequest(value: unknown): value is RecordPageRequest {
  return fitsProductShape(value, "RecordPageRequest")
}

export function recordHead(value: unknown): ConversationRecordsHeadResult {
  if (!fitsProductShape(value, "ConversationRecordsHeadResult"))
    throw new TypeError("Invalid record head response")
  return value as ConversationRecordsHeadResult
}

/** Decoded physical record. The sync-engine still validates the page envelope. */
export type DecodedRecord = {
  position: string
  id: string
  payload: Uint8Array
}

/** Echo and decoded records, ready for sync-engine's public validate_page. */
export type DecodedRecordPage = {
  request: RecordPageRequest
  records: DecodedRecord[]
}

export function recordPage(value: unknown): DecodedRecordPage {
  if (!fitsProductShape(value, "ConversationRecordsPageResult"))
    throw new TypeError("Invalid record page response")
  const page = value as { request: RecordPageRequest; records: RecordWireRecord[] }
  let total = 0
  const records: DecodedRecord[] = page.records.map((entry) => {
    const payload = canonicalBase64(entry.payload, bounds.maxPhysicalRecordPayloadBytes)
    total += payload.length
    if (total > bounds.maxPhysicalRecordPayloadBytes)
      throw new TypeError("Record page exceeds transport byte bound")
    return { position: entry.position, id: entry.id, payload }
  })
  return { request: page.request, records }
}

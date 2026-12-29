import {
  FRAME_VERSION,
  MAX_DOC_ID_BYTES,
  MAX_FRAME_PAYLOAD,
} from "../generated/protocol-limits"

export { FRAME_VERSION, MAX_DOC_ID_BYTES, MAX_FRAME_PAYLOAD }

const HEADER_FIXED_BYTES = 8
const encoder = new TextEncoder()
const decoder = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true })

export type SyncMessage =
  | { readonly kind: "sync_step_1"; readonly payload: Uint8Array }
  | { readonly kind: "sync_step_2"; readonly payload: Uint8Array }
  | { readonly kind: "update"; readonly payload: Uint8Array }
  | { readonly kind: "awareness"; readonly payload: Uint8Array }
  | { readonly kind: "ack"; readonly seq: bigint }
  | { readonly kind: "presence_left"; readonly writer: number }

export interface SyncFrame {
  readonly docId: string
  readonly message: SyncMessage
}

export type FrameDecodeError =
  | "truncated"
  | "unsupported_version"
  | "unknown_kind"
  | "invalid_doc_id"
  | "payload_too_large"
  | "malformed_ack"
  | "malformed_presence_left"
  | "trailing_bytes"

export type FrameDecodeResult =
  | { readonly ok: true; readonly frame: SyncFrame }
  | { readonly ok: false; readonly error: FrameDecodeError }

export function encodeSyncFrame(frame: SyncFrame): Uint8Array {
  const docBytes = encoder.encode(frame.docId)
  if (docBytes.byteLength === 0 || docBytes.byteLength > MAX_DOC_ID_BYTES) {
    throw new RangeError("invalid_doc_id")
  }
  let kindByte: number
  let payload: Uint8Array
  switch (frame.message.kind) {
    case "sync_step_1":
      kindByte = 1
      payload = frame.message.payload
      break
    case "sync_step_2":
      kindByte = 2
      payload = frame.message.payload
      break
    case "update":
      kindByte = 3
      payload = frame.message.payload
      break
    case "awareness":
      kindByte = 4
      payload = frame.message.payload
      break
    case "ack": {
      kindByte = 5
      if (frame.message.seq < 0n || frame.message.seq > 0xffff_ffff_ffff_ffffn) {
        throw new RangeError("malformed_ack")
      }
      payload = new Uint8Array(8)
      new DataView(payload.buffer).setBigUint64(0, frame.message.seq, false)
      break
    }
    case "presence_left": {
      kindByte = 6
      if (
        !Number.isInteger(frame.message.writer) ||
        frame.message.writer < 0 ||
        frame.message.writer > 0xffff_ffff
      ) {
        throw new RangeError("malformed_presence_left")
      }
      payload = new Uint8Array(4)
      new DataView(payload.buffer).setUint32(0, frame.message.writer, false)
      break
    }
  }
  if (payload.byteLength > MAX_FRAME_PAYLOAD) {
    throw new RangeError("payload_too_large")
  }
  const out = new Uint8Array(
    HEADER_FIXED_BYTES + docBytes.byteLength + payload.byteLength,
  )
  const view = new DataView(out.buffer)
  out[0] = FRAME_VERSION
  out[1] = kindByte
  view.setUint16(2, docBytes.byteLength, false)
  out.set(docBytes, 4)
  const payloadLenAt = 4 + docBytes.byteLength
  view.setUint32(payloadLenAt, payload.byteLength, false)
  out.set(payload, payloadLenAt + 4)
  return out
}

export function decodeSyncFrame(bytes: Uint8Array): FrameDecodeResult {
  if (bytes.byteLength < 4) {
    return { ok: false, error: "truncated" }
  }
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength)
  if (bytes[0] !== FRAME_VERSION) {
    return { ok: false, error: "unsupported_version" }
  }
  const kind = bytes[1]
  const docLen = view.getUint16(2, false)
  if (docLen === 0 || docLen > MAX_DOC_ID_BYTES) {
    return { ok: false, error: "invalid_doc_id" }
  }
  const payloadLenAt = 4 + docLen
  const payloadAt = payloadLenAt + 4
  if (bytes.byteLength < payloadAt) {
    return { ok: false, error: "truncated" }
  }
  let docId: string
  try {
    docId = decoder.decode(bytes.subarray(4, payloadLenAt))
  } catch {
    return { ok: false, error: "invalid_doc_id" }
  }
  const payloadLen = view.getUint32(payloadLenAt, false)
  if (payloadLen > MAX_FRAME_PAYLOAD) {
    return { ok: false, error: "payload_too_large" }
  }
  const end = payloadAt + payloadLen
  if (bytes.byteLength < end) {
    return { ok: false, error: "truncated" }
  }
  if (bytes.byteLength > end) {
    return { ok: false, error: "trailing_bytes" }
  }
  const payload = bytes.slice(payloadAt, end)
  switch (kind) {
    case 1:
      return { ok: true, frame: { docId, message: { kind: "sync_step_1", payload } } }
    case 2:
      return { ok: true, frame: { docId, message: { kind: "sync_step_2", payload } } }
    case 3:
      return { ok: true, frame: { docId, message: { kind: "update", payload } } }
    case 4:
      return { ok: true, frame: { docId, message: { kind: "awareness", payload } } }
    case 5: {
      if (payload.byteLength !== 8) {
        return { ok: false, error: "malformed_ack" }
      }
      const seq = new DataView(payload.buffer, payload.byteOffset, 8).getBigUint64(
        0,
        false,
      )
      return { ok: true, frame: { docId, message: { kind: "ack", seq } } }
    }
    case 6: {
      if (payload.byteLength !== 4) {
        return { ok: false, error: "malformed_presence_left" }
      }
      const writer = new DataView(payload.buffer, payload.byteOffset, 4).getUint32(
        0,
        false,
      )
      return { ok: true, frame: { docId, message: { kind: "presence_left", writer } } }
    }
    default:
      return { ok: false, error: "unknown_kind" }
  }
}

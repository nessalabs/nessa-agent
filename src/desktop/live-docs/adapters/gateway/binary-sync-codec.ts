import {
  FRAME_VERSION,
  MAX_DOC_ID_BYTES,
  MAX_FRAME_PAYLOAD,
} from "../generated/protocol-limits"

export { FRAME_VERSION, MAX_DOC_ID_BYTES, MAX_FRAME_PAYLOAD }

const HEADER_FIXED_BYTES = 8
const SYNC_STEP_2_META_BYTES = 13
const UPDATE_META_BYTES = 8
const AWARENESS_META_BYTES = 4
const encoder = new TextEncoder()
const decoder = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true })

export type SyncEndReason = "access_ended" | "removed" | "behind" | "reload"

export type SyncErrorCode =
  | "artifact_not_found"
  | "not_a_document"
  | "read_only"
  | "invalid_change"
  | "missing_changes"
  | "doc_too_large"
  | "live_limit_reached"
  | "live_ended"
  | "not_joined"
  | "unavailable"
  | "not_allowed"

const END_REASON_TO_BYTE: Record<SyncEndReason, number> = {
  access_ended: 1,
  removed: 2,
  behind: 3,
  reload: 4,
}

const BYTE_TO_END_REASON: Record<number, SyncEndReason> = {
  1: "access_ended",
  2: "removed",
  3: "behind",
  4: "reload",
}

const ERROR_CODE_TO_BYTE: Record<SyncErrorCode, number> = {
  artifact_not_found: 1,
  not_a_document: 2,
  read_only: 3,
  invalid_change: 4,
  missing_changes: 5,
  doc_too_large: 6,
  live_limit_reached: 7,
  live_ended: 8,
  not_joined: 9,
  unavailable: 10,
  not_allowed: 11,
}

const BYTE_TO_ERROR_CODE: Record<number, SyncErrorCode> = {
  1: "artifact_not_found",
  2: "not_a_document",
  3: "read_only",
  4: "invalid_change",
  5: "missing_changes",
  6: "doc_too_large",
  7: "live_limit_reached",
  8: "live_ended",
  9: "not_joined",
  10: "unavailable",
  11: "not_allowed",
}

export type SyncMessage =
  | { readonly kind: "sync_step_1"; readonly payload: Uint8Array }
  | {
      readonly kind: "sync_step_2"
      readonly writer: number
      readonly canWrite: boolean
      readonly head: bigint
      readonly payload: Uint8Array
    }
  | { readonly kind: "update"; readonly seq: bigint; readonly payload: Uint8Array }
  | { readonly kind: "awareness"; readonly writer: number; readonly payload: Uint8Array }
  | { readonly kind: "ack"; readonly seq: bigint }
  | { readonly kind: "presence_left"; readonly writer: number }
  | { readonly kind: "leave" }
  | { readonly kind: "ended"; readonly reason: SyncEndReason }
  | { readonly kind: "error"; readonly code: SyncErrorCode }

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
  | "malformed_sync_step_2"
  | "malformed_update"
  | "malformed_awareness"
  | "malformed_ack"
  | "malformed_presence_left"
  | "malformed_leave"
  | "malformed_ended"
  | "malformed_error"
  | "trailing_bytes"

export type FrameDecodeResult =
  | { readonly ok: true; readonly frame: SyncFrame }
  | { readonly ok: false; readonly error: FrameDecodeError }

function checkU32(value: number, error: string): void {
  if (!Number.isInteger(value) || value < 0 || value > 0xffff_ffff) {
    throw new RangeError(error)
  }
}

function checkU64(value: bigint, error: string): void {
  if (value < 0n || value > 0xffff_ffff_ffff_ffffn) {
    throw new RangeError(error)
  }
}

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
    case "sync_step_2": {
      kindByte = 2
      checkU32(frame.message.writer, "malformed_sync_step_2")
      checkU64(frame.message.head, "malformed_sync_step_2")
      payload = new Uint8Array(SYNC_STEP_2_META_BYTES + frame.message.payload.byteLength)
      const view = new DataView(payload.buffer)
      view.setUint32(0, frame.message.writer, false)
      payload[4] = frame.message.canWrite ? 1 : 0
      view.setBigUint64(5, frame.message.head, false)
      payload.set(frame.message.payload, SYNC_STEP_2_META_BYTES)
      break
    }
    case "update": {
      kindByte = 3
      checkU64(frame.message.seq, "malformed_update")
      payload = new Uint8Array(UPDATE_META_BYTES + frame.message.payload.byteLength)
      new DataView(payload.buffer).setBigUint64(0, frame.message.seq, false)
      payload.set(frame.message.payload, UPDATE_META_BYTES)
      break
    }
    case "awareness": {
      kindByte = 4
      checkU32(frame.message.writer, "malformed_awareness")
      payload = new Uint8Array(AWARENESS_META_BYTES + frame.message.payload.byteLength)
      new DataView(payload.buffer).setUint32(0, frame.message.writer, false)
      payload.set(frame.message.payload, AWARENESS_META_BYTES)
      break
    }
    case "ack": {
      kindByte = 5
      checkU64(frame.message.seq, "malformed_ack")
      payload = new Uint8Array(8)
      new DataView(payload.buffer).setBigUint64(0, frame.message.seq, false)
      break
    }
    case "presence_left": {
      kindByte = 6
      checkU32(frame.message.writer, "malformed_presence_left")
      payload = new Uint8Array(4)
      new DataView(payload.buffer).setUint32(0, frame.message.writer, false)
      break
    }
    case "leave":
      kindByte = 7
      payload = new Uint8Array(0)
      break
    case "ended":
      kindByte = 8
      payload = new Uint8Array([END_REASON_TO_BYTE[frame.message.reason]])
      break
    case "error":
      kindByte = 9
      payload = new Uint8Array([ERROR_CODE_TO_BYTE[frame.message.code]])
      break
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
  const payloadView = new DataView(payload.buffer, payload.byteOffset, payload.byteLength)
  switch (kind) {
    case 1:
      return { ok: true, frame: { docId, message: { kind: "sync_step_1", payload } } }
    case 2: {
      if (payload.byteLength < SYNC_STEP_2_META_BYTES) {
        return { ok: false, error: "malformed_sync_step_2" }
      }
      const writer = payloadView.getUint32(0, false)
      const flags = payload[4]
      if (flags !== 0 && flags !== 1) {
        return { ok: false, error: "malformed_sync_step_2" }
      }
      const head = payloadView.getBigUint64(5, false)
      return {
        ok: true,
        frame: {
          docId,
          message: {
            kind: "sync_step_2",
            writer,
            canWrite: flags === 1,
            head,
            payload: payload.slice(SYNC_STEP_2_META_BYTES),
          },
        },
      }
    }
    case 3: {
      if (payload.byteLength < UPDATE_META_BYTES) {
        return { ok: false, error: "malformed_update" }
      }
      const seq = payloadView.getBigUint64(0, false)
      return {
        ok: true,
        frame: {
          docId,
          message: { kind: "update", seq, payload: payload.slice(UPDATE_META_BYTES) },
        },
      }
    }
    case 4: {
      if (payload.byteLength < AWARENESS_META_BYTES) {
        return { ok: false, error: "malformed_awareness" }
      }
      const writer = payloadView.getUint32(0, false)
      return {
        ok: true,
        frame: {
          docId,
          message: {
            kind: "awareness",
            writer,
            payload: payload.slice(AWARENESS_META_BYTES),
          },
        },
      }
    }
    case 5: {
      if (payload.byteLength !== 8) {
        return { ok: false, error: "malformed_ack" }
      }
      const seq = payloadView.getBigUint64(0, false)
      return { ok: true, frame: { docId, message: { kind: "ack", seq } } }
    }
    case 6: {
      if (payload.byteLength !== 4) {
        return { ok: false, error: "malformed_presence_left" }
      }
      const writer = payloadView.getUint32(0, false)
      return { ok: true, frame: { docId, message: { kind: "presence_left", writer } } }
    }
    case 7: {
      if (payload.byteLength !== 0) {
        return { ok: false, error: "malformed_leave" }
      }
      return { ok: true, frame: { docId, message: { kind: "leave" } } }
    }
    case 8: {
      if (payload.byteLength !== 1) {
        return { ok: false, error: "malformed_ended" }
      }
      const byte = payload[0]
      const reason = byte === undefined ? undefined : BYTE_TO_END_REASON[byte]
      if (reason === undefined) {
        return { ok: false, error: "malformed_ended" }
      }
      return { ok: true, frame: { docId, message: { kind: "ended", reason } } }
    }
    case 9: {
      if (payload.byteLength !== 1) {
        return { ok: false, error: "malformed_error" }
      }
      const byte = payload[0]
      const code = byte === undefined ? undefined : BYTE_TO_ERROR_CODE[byte]
      if (code === undefined) {
        return { ok: false, error: "malformed_error" }
      }
      return { ok: true, frame: { docId, message: { kind: "error", code } } }
    }
    default:
      return { ok: false, error: "unknown_kind" }
  }
}

import * as Y from "yjs"
import { MAX_RELPOS_BYTES } from "../generated/protocol-limits"

export { MAX_RELPOS_BYTES }

export interface RelativeRangeAnchor {
  readonly startRelPos: Uint8Array
  readonly endRelPos: Uint8Array
}

export interface AbsoluteRange {
  readonly start: number
  readonly end: number
}

export function encodeRangeAnchor(
  text: Y.Text,
  start: number,
  end: number,
): RelativeRangeAnchor | undefined {
  const length = text.length
  if (
    !Number.isInteger(start) ||
    !Number.isInteger(end) ||
    start < 0 ||
    end < start ||
    end > length
  ) {
    return undefined
  }
  const startRelPos = Y.encodeRelativePosition(
    Y.createRelativePositionFromTypeIndex(text, start, 0),
  )
  const endRelPos = Y.encodeRelativePosition(
    Y.createRelativePositionFromTypeIndex(text, end, -1),
  )
  if (
    startRelPos.byteLength === 0 ||
    endRelPos.byteLength === 0 ||
    startRelPos.byteLength > MAX_RELPOS_BYTES ||
    endRelPos.byteLength > MAX_RELPOS_BYTES
  ) {
    return undefined
  }
  return { startRelPos, endRelPos }
}

export function resolveRangeAnchor(
  doc: Y.Doc,
  anchor: RelativeRangeAnchor,
): AbsoluteRange | undefined {
  if (
    anchor.startRelPos.byteLength === 0 ||
    anchor.endRelPos.byteLength === 0 ||
    anchor.startRelPos.byteLength > MAX_RELPOS_BYTES ||
    anchor.endRelPos.byteLength > MAX_RELPOS_BYTES
  ) {
    return undefined
  }
  try {
    const startPos = Y.createAbsolutePositionFromRelativePosition(
      Y.decodeRelativePosition(anchor.startRelPos),
      doc,
    )
    const endPos = Y.createAbsolutePositionFromRelativePosition(
      Y.decodeRelativePosition(anchor.endRelPos),
      doc,
    )
    if (!startPos || !endPos || startPos.type !== endPos.type) {
      return undefined
    }
    const start = Math.min(startPos.index, endPos.index)
    const end = Math.max(startPos.index, endPos.index)
    return { start, end }
  } catch {
    return undefined
  }
}

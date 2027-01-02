import { fromBase64, toBase64 } from "@nessa/client/internal"
import * as Y from "yjs"
import {
  encodeByteSpanAnchor,
  resolveByteSpanAnchor,
  type AbsoluteRange,
} from "./relative-anchors"

export interface EncodedRelposAnchor {
  readonly startRelpos: string
  readonly endRelpos: string
}

export interface RelposMirror {
  apply(update: Uint8Array, fresh?: boolean): void
  encode(span: AbsoluteRange): EncodedRelposAnchor | undefined
  resolve(anchor: {
    readonly startRelpos?: string
    readonly endRelpos?: string
  }): AbsoluteRange | undefined
  destroy(): void
}

const MARKDOWN_ROOT = "markdown"

function applyQuietly(doc: Y.Doc | undefined, update: Uint8Array): void {
  if (!doc || update.byteLength === 0) return
  try {
    Y.applyUpdate(doc, update)
  } catch {
    return
  }
}

export function createRelposMirror(): RelposMirror {
  let doc: Y.Doc | undefined
  return {
    apply(update, fresh = false) {
      if (fresh || !doc) {
        doc?.destroy()
        doc = new Y.Doc()
      }
      applyQuietly(doc, update)
    },
    encode(span) {
      if (!doc) return undefined
      const encoded = encodeByteSpanAnchor(doc.getText(MARKDOWN_ROOT), span)
      if (!encoded) return undefined
      return {
        startRelpos: toBase64(encoded.startRelPos),
        endRelpos: toBase64(encoded.endRelPos),
      }
    },
    resolve({ startRelpos, endRelpos }) {
      if (!doc || !startRelpos || !endRelpos) return undefined
      try {
        const startRelPos = fromBase64(startRelpos)
        const endRelPos = fromBase64(endRelpos)
        return resolveByteSpanAnchor(doc, doc.getText(MARKDOWN_ROOT), {
          startRelPos,
          endRelPos,
        })
      } catch {
        return undefined
      }
    },
    destroy() {
      doc?.destroy()
      doc = undefined
    },
  }
}

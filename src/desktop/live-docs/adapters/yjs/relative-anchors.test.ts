import { describe, expect, it } from "vitest"
import * as Y from "yjs"
import {
  encodeByteSpanAnchor,
  encodeRangeAnchor,
  MAX_RELPOS_BYTES,
  resolveByteSpanAnchor,
  resolveRangeAnchor,
} from "./relative-anchors"

describe("relative-anchors", () => {
  it("tracks an anchored comment range across concurrent edits before, inside, and after it", () => {
    const docA = new Y.Doc()
    const textA = docA.getText("content")
    textA.insert(0, "Alpha beta gamma delta")

    const anchor = encodeRangeAnchor(textA, 6, 10)
    expect(anchor).toBeDefined()
    expect(textA.toString().slice(6, 10)).toBe("beta")

    const docB = new Y.Doc()
    Y.applyUpdate(docB, Y.encodeStateAsUpdate(docA))

    docA.getText("content").insert(0, "PREFIX: ")
    docB.getText("content").insert(10, "-edited")
    Y.applyUpdate(docA, Y.encodeStateAsUpdate(docB))
    Y.applyUpdate(docB, Y.encodeStateAsUpdate(docA))

    const resolvedA = resolveRangeAnchor(docA, anchor!)
    const resolvedB = resolveRangeAnchor(docB, anchor!)
    expect(resolvedA).toEqual(resolvedB)
    expect(
      docA.getText("content").toString().slice(resolvedA!.start, resolvedA!.end),
    ).toBe("beta")
  })

  it("converts UTF-8 byte spans across multi-byte characters and concurrent shifts", () => {
    const doc = new Y.Doc()
    const text = doc.getText("markdown")
    text.insert(0, "Hi 🚀 alpha\nbeta")
    const encoder = new TextEncoder()
    const decoder = new TextDecoder()
    const start = encoder.encode("Hi 🚀 ").length
    const end = start + encoder.encode("alpha").length

    const anchor = encodeByteSpanAnchor(text, { start, end })
    expect(anchor).toBeDefined()
    if (!anchor) return

    text.insert(0, "é ")
    const resolved = resolveByteSpanAnchor(doc, text, anchor)
    expect(resolved).toBeDefined()
    if (!resolved) return
    const bytes = encoder.encode(text.toString())
    expect(decoder.decode(bytes.subarray(resolved.start, resolved.end))).toBe("alpha")

    const bomDoc = new Y.Doc()
    const bomText = bomDoc.getText("markdown")
    bomText.insert(0, "\uFEFFHello world")
    const bomStart = encoder.encode("\uFEFFHello ").length
    const bomEnd = bomStart + encoder.encode("world").length
    const bomAnchor = encodeByteSpanAnchor(bomText, { start: bomStart, end: bomEnd })
    expect(bomAnchor).toBeDefined()
    if (bomAnchor) {
      const bomResolved = resolveByteSpanAnchor(bomDoc, bomText, bomAnchor)
      expect(bomResolved).toEqual({ start: bomStart, end: bomEnd })
    }

    expect(encodeByteSpanAnchor(text, { start: 1, end: 2 })).toBeUndefined()
  })

  it("rejects out-of-bounds, empty, and oversized relative position anchors", () => {
    const doc = new Y.Doc()
    const text = doc.getText("content")
    text.insert(0, "hello")

    expect(encodeRangeAnchor(text, -1, 2)).toBeUndefined()
    expect(encodeRangeAnchor(text, 4, 2)).toBeUndefined()
    expect(encodeRangeAnchor(text, 0, 10)).toBeUndefined()

    expect(
      resolveRangeAnchor(doc, {
        startRelPos: new Uint8Array(0),
        endRelPos: new Uint8Array([1]),
      }),
    ).toBeUndefined()
    expect(
      resolveRangeAnchor(doc, {
        startRelPos: new Uint8Array(MAX_RELPOS_BYTES + 1),
        endRelPos: new Uint8Array([1]),
      }),
    ).toBeUndefined()
    expect(
      resolveRangeAnchor(doc, {
        startRelPos: new Uint8Array([0xff, 0xff]),
        endRelPos: new Uint8Array([0xff, 0xff]),
      }),
    ).toBeUndefined()
  })
})

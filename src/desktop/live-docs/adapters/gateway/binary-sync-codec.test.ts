import { describe, expect, it } from "vitest"
import {
  decodeSyncFrame,
  encodeSyncFrame,
  MAX_DOC_ID_BYTES,
  type SyncFrame,
} from "./binary-sync-codec"

describe("binary-sync-codec", () => {
  it("round-trips every SyncFrame message kind with exact wire format", () => {
    const frames: SyncFrame[] = [
      {
        docId: "doc-1",
        message: { kind: "sync_step_1", payload: new Uint8Array([0, 1]) },
      },
      {
        docId: "doc-1",
        message: {
          kind: "sync_step_2",
          writer: 42,
          canWrite: true,
          head: 99n,
          payload: new Uint8Array([9, 8, 7]),
        },
      },
      {
        docId: "doc-1",
        message: {
          kind: "sync_step_2",
          writer: 7,
          canWrite: false,
          head: 0n,
          payload: new Uint8Array(0),
        },
      },
      {
        docId: "doc-2",
        message: { kind: "update", seq: 123n, payload: new Uint8Array([42, 43]) },
      },
      {
        docId: "doc-2",
        message: {
          kind: "awareness",
          writer: 17,
          payload: new TextEncoder().encode("cursor:12"),
        },
      },
      { docId: "doc-2", message: { kind: "ack", seq: 987_654_321n } },
      { docId: "doc-2", message: { kind: "presence_left", writer: 42 } },
      { docId: "doc-2", message: { kind: "leave" } },
      { docId: "doc-2", message: { kind: "ended", reason: "access_ended" } },
      { docId: "doc-2", message: { kind: "error", code: "read_only" } },
    ]
    for (const frame of frames) {
      const wire = encodeSyncFrame(frame)
      const decoded = decodeSyncFrame(wire)
      expect(decoded).toEqual({ ok: true, frame })
    }
  })

  it("matches the Rust SyncFrame wire byte layout for Ack and PresenceLeft", () => {
    const ackWire = encodeSyncFrame({
      docId: "a",
      message: { kind: "ack", seq: 1n },
    })
    expect(Array.from(ackWire)).toEqual([
      1, 5, 0, 1, 97, 0, 0, 0, 8, 0, 0, 0, 0, 0, 0, 0, 1,
    ])

    const leftWire = encodeSyncFrame({
      docId: "a",
      message: { kind: "presence_left", writer: 42 },
    })
    expect(Array.from(leftWire)).toEqual([1, 6, 0, 1, 97, 0, 0, 0, 4, 0, 0, 0, 42])
  })

  it("rejects corrupt, truncated, oversized, and trailing-byte frames", () => {
    expect(decodeSyncFrame(new Uint8Array([]))).toEqual({ ok: false, error: "truncated" })
    expect(decodeSyncFrame(new Uint8Array([2, 1, 0, 1, 97, 0, 0, 0, 0]))).toEqual({
      ok: false,
      error: "unsupported_version",
    })
    expect(decodeSyncFrame(new Uint8Array([1, 99, 0, 1, 97, 0, 0, 0, 0]))).toEqual({
      ok: false,
      error: "unknown_kind",
    })
    expect(
      decodeSyncFrame(new Uint8Array([1, 2, 0, 1, 97, 0, 0, 0, 4, 0, 0, 0, 1])),
    ).toEqual({
      ok: false,
      error: "malformed_sync_step_2",
    })
    expect(
      decodeSyncFrame(new Uint8Array([1, 3, 0, 1, 97, 0, 0, 0, 4, 1, 2, 3, 4])),
    ).toEqual({
      ok: false,
      error: "malformed_update",
    })
    expect(decodeSyncFrame(new Uint8Array([1, 4, 0, 1, 97, 0, 0, 0, 2, 1, 2]))).toEqual({
      ok: false,
      error: "malformed_awareness",
    })
    expect(
      decodeSyncFrame(new Uint8Array([1, 5, 0, 1, 97, 0, 0, 0, 4, 1, 2, 3, 4])),
    ).toEqual({
      ok: false,
      error: "malformed_ack",
    })
    expect(decodeSyncFrame(new Uint8Array([1, 6, 0, 1, 97, 0, 0, 0, 2, 1, 2]))).toEqual({
      ok: false,
      error: "malformed_presence_left",
    })
    expect(decodeSyncFrame(new Uint8Array([1, 7, 0, 1, 97, 0, 0, 0, 1, 0]))).toEqual({
      ok: false,
      error: "malformed_leave",
    })
    expect(decodeSyncFrame(new Uint8Array([1, 8, 0, 1, 97, 0, 0, 0, 1, 99]))).toEqual({
      ok: false,
      error: "malformed_ended",
    })
    expect(decodeSyncFrame(new Uint8Array([1, 9, 0, 1, 97, 0, 0, 0, 1, 99]))).toEqual({
      ok: false,
      error: "malformed_error",
    })
    const valid = encodeSyncFrame({
      docId: "doc",
      message: { kind: "update", seq: 1n, payload: new Uint8Array([1, 2]) },
    })
    const withTrailing = new Uint8Array(valid.byteLength + 1)
    withTrailing.set(valid)
    withTrailing[valid.byteLength] = 0xff
    expect(decodeSyncFrame(withTrailing)).toEqual({ ok: false, error: "trailing_bytes" })

    expect(() =>
      encodeSyncFrame({
        docId: "",
        message: { kind: "ack", seq: 1n },
      }),
    ).toThrow(RangeError)
    expect(() =>
      encodeSyncFrame({
        docId: "x".repeat(MAX_DOC_ID_BYTES + 1),
        message: { kind: "ack", seq: 1n },
      }),
    ).toThrow(RangeError)
  })

  it("preserves leading U+FEFF BOM characters in document IDs", () => {
    for (const docId of ["\ufeffdoc", "\ufeff"]) {
      const frame: SyncFrame = { docId, message: { kind: "ack", seq: 7n } }
      expect(decodeSyncFrame(encodeSyncFrame(frame))).toEqual({ ok: true, frame })
    }
  })

  it("keeps generated protocol limits synchronized with Rust owners", async () => {
    const { readFileSync } = await import("node:fs")
    const { resolve } = await import("node:path")
    const { renderLiveDocsLimits } =
      await import("../../../../../scripts/generate-live-docs-limits.mjs")
    const generated = readFileSync(
      resolve(
        process.cwd(),
        "src/desktop/live-docs/adapters/generated/protocol-limits.ts",
      ),
      "utf8",
    )
    expect(generated).toBe(renderLiveDocsLimits())
  })
})

import { describe, expect, it } from "vitest"
import {
  pendingAcknowledged,
  pendingRefused,
  pendingSent,
  pendingStillShown,
} from "./artifact-comment-pending"

describe("pending comment rows", () => {
  it("shows a sent comment until a listing at its acknowledged change arrives", () => {
    const sent = pendingSent([], { requestId: "a", text: "Tighten this" })
    expect(pendingStillShown(sent, 9)).toHaveLength(1)
    const acknowledged = pendingAcknowledged(sent, "a", 10)
    expect(pendingStillShown(acknowledged, 9)).toHaveLength(1)
    expect(pendingStillShown(acknowledged, 10)).toHaveLength(0)
    expect(pendingStillShown(acknowledged, 11)).toHaveLength(0)
  })

  it("keys rows by request so a retry replaces its row and a refusal drops only it", () => {
    let rows = pendingSent([], { requestId: "a", text: "one" })
    rows = pendingSent(rows, { requestId: "b", text: "two", replyTo: "t" })
    rows = pendingSent(rows, { requestId: "a", text: "one" })
    expect(rows.map((row) => row.requestId)).toEqual(["b", "a"])
    expect(pendingRefused(rows, "a").map((row) => row.requestId)).toEqual(["b"])
  })

  it("ignores an acknowledgement for a row it does not hold", () => {
    const rows = pendingSent([], { requestId: "a", text: "one" })
    expect(pendingAcknowledged(rows, "z", 4)).toEqual(rows)
  })
})

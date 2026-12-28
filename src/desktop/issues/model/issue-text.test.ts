import { describe, expect, it } from "vitest"
import { issueBounds } from "@nessa/client/internal"
import {
  fitBytes,
  gatewayText,
  issueText,
  issueTitle,
  tooLongText,
  utf8Bytes,
} from "./issue-text"

describe("an issue's text as the gateway takes it", () => {
  it("keeps \\n line endings and \\t, and drops other control characters", () => {
    expect(gatewayText("  one\r\ntwo\rthree\u001b[0m\u0007\tfour  ")).toBe(
      "one\ntwo\nthree[0m\tfour",
    )
  })

  it("cuts a title by UTF-8 bytes, between whole characters", () => {
    const wide = "界".repeat(100)
    const title = issueTitle(wide, issueBounds)
    expect(utf8Bytes(title)).toBeLessThanOrEqual(issueBounds.titleBytes)
    expect(title.endsWith("…")).toBe(true)
    const astral = fitBytes("😀".repeat(10), 9)
    expect(astral).toBe("😀…")
    expect(utf8Bytes(astral)).toBeLessThanOrEqual(9)
  })

  it("leaves a title that fits as it is", () => {
    expect(issueTitle("Fix the export button. It does nothing.", issueBounds)).toBe(
      "Fix the export button",
    )
  })

  it("never cuts what a person wrote: a text past the bound is said", () => {
    const bounds = { titleBytes: 256, textBytes: 16 }
    expect(issueText("  ", bounds)).toEqual({ kind: "empty" })
    expect(issueText("short\r\n", bounds)).toEqual({ kind: "fits", text: "short" })
    const long = issueText("é".repeat(9), bounds)
    expect(long).toEqual({ kind: "too-long", bytes: 18, max: 16 })
    expect(tooLongText({ bytes: 20_000, max: 16_384 })).toBe(
      "This is 20 KB. Keep it under 16 KB.",
    )
  })
})

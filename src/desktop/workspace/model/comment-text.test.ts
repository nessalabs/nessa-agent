import { artifactBounds } from "@nessa/client/internal"
import { describe, expect, it } from "vitest"
import { commentTextOf } from "./artifacts"

describe("comment text before it is sent", () => {
  it("sends the trimmed text", () => {
    expect(commentTextOf("  Tighten this.\n", artifactBounds)).toEqual({
      text: "Tighten this.",
    })
  })

  it("refuses blank text, a byte-order mark alone included", () => {
    for (const blank of ["", "   ", "\n\t", "　", "﻿"])
      expect(commentTextOf(blank, artifactBounds)).toEqual({ refused: "blank-text" })
  })

  it("refuses text holding NUL", () => {
    expect(commentTextOf("a\u0000b", artifactBounds)).toEqual({
      refused: "text-not-allowed",
    })
  })

  it("refuses text over the byte limit, counted in UTF-8", () => {
    const limit = artifactBounds.commentTextBytes
    expect(commentTextOf("a".repeat(limit), artifactBounds)).toEqual({
      text: "a".repeat(limit),
    })
    expect(commentTextOf("é".repeat(limit / 2 + 1), artifactBounds)).toEqual({
      refused: "text-too-long",
    })
  })
})

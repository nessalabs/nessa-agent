import { describe, expect, it } from "vitest"
import {
  composerShapeFor,
  defaultComposerLayout,
  type ComposerContents,
} from "./composer-layout"

const empty: ComposerContents = {
  page: false,
  attached: false,
  speaking: false,
  draft: "",
  overflowsLine: false,
}

describe("composerShapeFor", () => {
  it("takes one line unless the composer is asked for two rows", () => {
    expect(defaultComposerLayout).toBe("below")
    expect(composerShapeFor("line", empty)).toBe("line")
    expect(composerShapeFor("below", empty)).toBe("line")
    expect(composerShapeFor("rows", empty)).toBe("rows")
  })

  it.each([
    ["a second line", { draft: "one\ntwo" }],
    ["words past the end of the line", { draft: "long", overflowsLine: true }],
    ["an attachment", { attached: true }],
    ["the page", { page: true }],
  ])("[COMPOSER-002|unit|grows-for-its-contents] grows to two rows for %s", (_, more) => {
    expect(composerShapeFor("line", { ...empty, ...more })).toBe("rows")
    expect(composerShapeFor("below", { ...empty, ...more })).toBe("rows")
  })
})

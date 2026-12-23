import { describe, expect, it } from "vitest"
import { copyFrom } from "./bring"

describe("a link to copy an app from", () => {
  it.each([
    [" https://trip-sam.nessa.page/ ", "https://trip-sam.nessa.page"],
    ["https://nessa.page/p/4kq9#lisbon-trip", "https://nessa.page/p/4kq9"],
    ["https://trip-sam.nessa.page?from=mail", "https://trip-sam.nessa.page"],
  ])("[BUILDUI-005|test|link-only] asks for %s by its address alone", (link, url) => {
    expect(copyFrom(link)).toEqual({ kind: "copy", url, place: {} })
  })

  it("[BUILDUI-005|test|copy-place] asks for the folder or project it goes to", () => {
    const place = { folderId: "team" }
    const url = "https://trip-sam.nessa.page"
    expect(copyFrom(url, place)).toEqual({ kind: "copy", url, place })
  })

  it.each(["", "trip", "http://trip-sam.nessa.page", "javascript:alert(1)"])(
    "[BUILDUI-005|test|link-only] takes no copy from %j",
    (link) => {
      expect(copyFrom(link)).toBeUndefined()
    },
  )
})

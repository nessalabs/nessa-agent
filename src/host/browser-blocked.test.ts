import { describe, expect, it } from "vitest"
import { blockedNotice } from "./window"

describe("blocked browser notice", () => {
  it("reads the key and the sentence the host owns", () => {
    expect(blockedNotice({ key: "tab", message: "This site is blocked." })).toEqual({
      key: "tab",
      message: "This site is blocked.",
      page: null,
    })
    expect(
      blockedNotice({ key: "tab", message: "Refused", page: "https://a.test/" })?.page,
    ).toBe("https://a.test/")
    expect(blockedNotice({ key: "tab" })).toBeNull()
    expect(blockedNotice({ message: "This download is blocked." })).toBeNull()
    expect(blockedNotice({ key: "tab", message: "" })).toBeNull()
    const inherited = Object.create({ key: "tab", message: "This site is blocked." })
    expect(blockedNotice(inherited)).toBeNull()
  })
})

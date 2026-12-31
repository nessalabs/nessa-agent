import { describe, expect, it } from "vitest"
import { appName } from "./app-name"

describe("appName", () => {
  it("reads an app id as a sentence-case name", () => {
    expect(appName("student-workspace")).toBe("Student workspace")
    expect(appName("notes")).toBe("Notes")
    expect(appName("imessage")).toBe("iMessage")
    expect(appName("my_app.v2")).toBe("My app v2")
  })

  it("keeps an id with no word characters as it is", () => {
    expect(appName("---")).toBe("---")
  })
})

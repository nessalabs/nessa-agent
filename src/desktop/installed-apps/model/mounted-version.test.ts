import { describe, expect, it } from "vitest"
import { listedDigest, seeListedDigest, unseenVersion } from "./mounted-version"

describe("mounted app version (PLUGIN-005)", () => {
  it("takes the first listed digest without asking for a reload", () => {
    const seen = seeListedDigest(unseenVersion("notes"), "notes", "a")
    expect(seen).toEqual({ appId: "notes", digest: "a", generation: 0 })
  })

  it("asks for a reload when the listing names a different installed digest", () => {
    const first = seeListedDigest(unseenVersion("notes"), "notes", "a")
    expect(seeListedDigest(first, "notes", "b")).toEqual({
      appId: "notes",
      digest: "b",
      generation: 1,
    })
  })

  it("keeps the same version when the digest is unchanged or not yet listed", () => {
    const first = seeListedDigest(unseenVersion("notes"), "notes", "a")
    expect(seeListedDigest(first, "notes", "a")).toBe(first)
    expect(seeListedDigest(first, "notes", undefined)).toBe(first)
  })

  it("starts over for another app", () => {
    const first = seeListedDigest(
      seeListedDigest(unseenVersion("notes"), "notes", "a"),
      "notes",
      "b",
    )
    expect(seeListedDigest(first, "tasks", "c")).toEqual({
      appId: "tasks",
      digest: "c",
      generation: 0,
    })
  })

  it("reads the listed digest of one app", () => {
    const apps = [
      { pluginId: "notes", digest: "a" },
      { pluginId: "tasks", digest: "b" },
    ]
    expect(listedDigest(apps, "tasks")).toBe("b")
    expect(listedDigest(apps, "gone")).toBeUndefined()
    expect(listedDigest(undefined, "notes")).toBeUndefined()
  })
})

import { describe, expect, it } from "vitest"
import { DEFAULT_CHANNEL_ID, qualifyEntityId } from "./gateway-id"
import { forProjectWords, inProjectWords } from "./project-words"

describe("NOPROJECT-004: no project is never said as a project's name", () => {
  it("says where the work is", () => {
    const remote = qualifyEntityId("studio", DEFAULT_CHANNEL_ID)
    expect(inProjectWords(DEFAULT_CHANNEL_ID, "No project")).toBe("no project")
    expect(forProjectWords(remote, "No project")).toBe("work in no project")
  })

  it("keeps a made project's own name", () => {
    expect(inProjectWords("ch_1", "No project")).toBe("No project")
    expect(forProjectWords("ch_1", "Payments")).toBe("Payments")
  })
})

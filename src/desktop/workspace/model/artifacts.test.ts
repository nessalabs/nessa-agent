import { describe, expect, it } from "vitest"
import { artifactTitleOf } from "./artifacts"

describe("an artifact's title", () => {
  it("drops one recognized ending and keeps the rest of a dotted name", () => {
    expect(artifactTitleOf("release.v2.dashboard.json")).toBe("Release.v2")
    expect(artifactTitleOf("release.v2.md")).toBe("Release.v2")
    expect(artifactTitleOf("open_issues.dashboard.json")).toBe("Open issues")
    expect(artifactTitleOf("weekly-report.html")).toBe("Weekly report")
  })
})

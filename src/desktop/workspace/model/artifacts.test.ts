import { describe, expect, it } from "vitest"
import { fileOf } from "../../library/model/library-row"
import { versionOfFile } from "../ui/artifacts/use-artifact"
import { artifactTitleOf } from "./artifacts"
import type { FilePart } from "./transcript"

describe("an artifact's title", () => {
  it("drops one recognized ending and keeps the rest of a dotted name", () => {
    expect(artifactTitleOf({ name: "release.v2.dashboard.json" })).toBe("Release.v2")
    expect(artifactTitleOf({ name: "release.v2.md" })).toBe("Release.v2")
    expect(artifactTitleOf({ name: "open_issues.dashboard.json" })).toBe("Open issues")
    expect(artifactTitleOf({ name: "weekly-report.html" })).toBe("Weekly report")
  })

  it("[LIBRARY-029|test|one-title-everywhere] is the heading as it was written, when there is one", () => {
    const title = "follow-up_notes v1.2"
    const file = { name: "doc.md", title, mediaType: "text/markdown" }
    expect(artifactTitleOf(file)).toBe(title)
    const part: FilePart = {
      ...{ kind: "file", artifactId: "a", version: 1, digest: "d", size: 1 },
      ...file,
    }
    expect(artifactTitleOf(versionOfFile(part))).toBe(title)
    const { kind: _, ...listed } = part
    expect(artifactTitleOf(fileOf({ gatewayId: "g", ...listed }))).toBe(title)
  })
})

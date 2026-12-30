import { describe, expect, it } from "vitest"
import {
  applyArtifactNews,
  artifactReadsWanted,
  nothingShown,
  type ArtifactShown,
} from "./artifact-view"
import type { ArtifactVersion } from "./artifacts"

const shown: ArtifactShown = { ...nothingShown, versionChange: 4, commentsChange: 5 }

describe("which reads an artifact change calls for", () => {
  it("[ARTIFACT-018] reads each part that is behind the change, whatever kind it was", () => {
    expect(artifactReadsWanted(shown, 7)).toEqual({ version: true, comments: true })
    expect(artifactReadsWanted(shown, 5)).toEqual({ version: true, comments: false })
  })

  it("reads nothing for a change already shown, or once the artifact is gone", () => {
    expect(artifactReadsWanted(shown, 4)).toEqual({ version: false, comments: false })
    expect(artifactReadsWanted({ ...shown, gone: true }, 9)).toEqual({
      version: false,
      comments: false,
    })
  })

  it("keeps the version it shows when only comments changed, and takes another name", () => {
    const version: ArtifactVersion = {
      artifactId: "a",
      version: 1,
      name: "plan.md",
      digest: "d",
      mediaType: "text/markdown",
      size: 1,
      author: { kind: "person", person: "" },
      recordedAt: 0,
    }
    const read = (before: ArtifactShown, change: number, name: string, title?: string) =>
      applyArtifactNews(before, {
        kind: "version",
        change,
        version: { ...version, name, ...(title === undefined ? {} : { title }) },
        named: false,
        edits: [],
      })
    const first = read(nothingShown, 1, "plan.md")
    const commented = read(first, 2, "plan.md")
    expect(commented.versionChange).toBe(2)
    expect(commented.version).toBe(first.version)
    expect(read(commented, 3, "trip.md").version?.name).toBe("trip.md")
    const titled = read(commented, 3, "plan.md", "The plan")
    expect(titled.version?.title).toBe("The plan")
    expect(read(titled, 4, "plan.md").version).not.toHaveProperty("title")
  })
})

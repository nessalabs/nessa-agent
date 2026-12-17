import { describe, expect, it } from "vitest"
import { artifactReadsWanted, nothingShown, type ArtifactShown } from "./artifact-view"

const shown: ArtifactShown = { ...nothingShown, versionChange: 4, commentsChange: 5 }

describe("which reads an artifact change calls for", () => {
  it("[ARTIFACT-018] reads the comments too when a version change covers a comment change", () => {
    expect(artifactReadsWanted(shown, { kind: "version", change: 7 })).toEqual({
      version: true,
      comments: true,
    })
  })

  it("reads only the comments for a comment change", () => {
    expect(artifactReadsWanted(shown, { kind: "comments", change: 6 })).toEqual({
      version: false,
      comments: true,
    })
  })

  it("reads nothing for a change already shown, or once the artifact is gone", () => {
    expect(artifactReadsWanted(shown, { kind: "comments", change: 5 })).toEqual({
      version: false,
      comments: false,
    })
    expect(
      artifactReadsWanted({ ...shown, gone: true }, { kind: "version", change: 9 }),
    ).toEqual({ version: false, comments: false })
  })
})

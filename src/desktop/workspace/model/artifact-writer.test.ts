import { describe, expect, it } from "vitest"
import { artifactWriterName } from "./artifact-writer"

describe("PLUGIN-010", () => {
  it("names the app and the person it saved an artifact for", () => {
    expect(
      artifactWriterName(
        { kind: "person", person: "p-1", personName: "Ada", app: "student-workspace" },
        "Claude",
      ),
    ).toBe("Student workspace for Ada")
    expect(
      artifactWriterName(
        { kind: "person", person: "p-1", app: "student-workspace" },
        "Claude",
      ),
    ).toBe("Student workspace for Unnamed person")
  })

  it("names the agent or the person when no app wrote it", () => {
    expect(artifactWriterName({ kind: "agent", person: "p-1" }, "Claude")).toBe("Claude")
    expect(
      artifactWriterName({ kind: "person", person: "p-1", personName: "Ada" }, "Claude"),
    ).toBe("Ada")
  })
})

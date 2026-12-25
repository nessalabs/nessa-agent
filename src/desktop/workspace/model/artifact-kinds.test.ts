import { readFileSync } from "node:fs"
import { ArtifactKind } from "@nessa/client/internal"
import { expect, it } from "vitest"
import { artifactKindOf } from "./artifacts"
import { libraryKindOf, libraryKinds } from "./artifact-library"

const shared = JSON.parse(
  readFileSync(
    new URL(
      "../../../../crates/nessa-conversation/tests/fixtures/artifact-kinds.json",
      import.meta.url,
    ),
    "utf8",
  ),
) as { cases: { mediaType: string; chip: string; library: string }[] }

it("calls a published file what the Library's kind table expects of the chip", () => {
  for (const case_ of shared.cases) {
    expect(artifactKindOf({ mediaType: case_.mediaType, name: "file" })).toBe(case_.chip)
  }
})

it("knows every kind the Library's table gives, and reads an unknown one as other", () => {
  for (const case_ of shared.cases) {
    expect(libraryKindOf(case_.library)).toBe(case_.library)
  }
  expect(libraryKindOf("hologram")).toBe("other")
})

it("names exactly the kinds the schema's ArtifactKind names", () => {
  expect([...libraryKinds].sort()).toEqual(Object.values(ArtifactKind).sort())
})

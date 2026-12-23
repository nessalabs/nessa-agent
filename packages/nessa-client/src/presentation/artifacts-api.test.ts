import { expect, it, vi } from "vitest"
import { createArtifactsApi } from "./artifacts-api.js"

const artifactId = "0f".repeat(16)

const version = (number: number) => ({
  artifactId,
  version: number,
  source: { kind: "person" },
  actor: { kind: "person", person: "kai", surface: "desktop" },
  recordedAt: number,
  name: "plan.md",
  digest: `sha256:${"0f".repeat(32)}`,
  mimeType: "text/markdown",
  size: 8,
})

it("[ARTIFACT-024|test|reads-every-page] reads every page of the versions as one list", async () => {
  const pages = [
    { artifactId, versions: [version(1), version(2)], more: true, change: 4 },
    { artifactId, versions: [version(3)], more: false, change: 5 },
  ]
  const request = vi.fn(async () => pages.shift())
  const { versions } = createArtifactsApi({ request })
  expect(await versions({ artifactId })).toEqual({
    artifactId,
    versions: [1, 2, 3].map(version),
    change: 5,
  })
  expect(request.mock.calls).toEqual([
    ["artifact.versions", { artifactId }],
    ["artifact.versions", { artifactId, after: 2 }],
  ])
})

import { expect, it, vi } from "vitest"
import { createArtifactsApi } from "./artifacts-api.js"
import { followed } from "./testing/followed.js"

it("[ARTSTORE-028|test|read-as-it-stands] follows one artifact as it stands, and throws what it cannot read", async () => {
  const { connection, follower } = followed()
  const artifactId = "a".repeat(32)
  const follow = createArtifactsApi({ request: vi.fn() }, follower).follow(artifactId)
  const tell = (change: unknown) =>
    connection.say("changed", { followId: "f1", whole: true, change })
  const first = follow.next()
  expect(connection.sends).toMatchObject([
    { method: "artifact.follow", params: { followId: "f1", artifactId } },
  ])
  tell({ version: 2, change: 4 })
  expect((await first).value).toEqual({
    start: true,
    more: false,
    changes: [{ version: 2, change: 4 }],
  })
  const second = follow.next()
  tell({ version: 2 })
  await expect(second).rejects.toThrow("change")
})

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
  const { versions } = createArtifactsApi({ request }, followed().follower)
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

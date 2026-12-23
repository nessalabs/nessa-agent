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

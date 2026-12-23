import { expect, it, vi } from "vitest"
import { ConnectionFollows } from "../application/connection-follows.js"
import { FakeConnection } from "../ports/testing/fake-connection.js"
import { ManualClock } from "../ports/testing/manual-clock.js"
import { createArtifactsApi } from "./artifacts-api.js"

it("[ARTSTORE-028|test|read-as-it-stands] follows one artifact as it stands, and throws what it cannot read", async () => {
  const connection = new FakeConnection()
  const follower = new ConnectionFollows({
    connection,
    clock: new ManualClock(),
    chance: () => 1,
    rules: {},
    sharedRefusals: [],
    answerWithinMs: 1,
    words: { changed: "changed", ended: "ended", stop: "stop" },
    readChanged: (payload) => payload as never,
    readEnded: (payload) => payload as never,
  })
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
    changes: [{ version: 2, change: 4 }],
  })
  const second = follow.next()
  tell({ version: 2 })
  await expect(second).rejects.toThrow("change")
})

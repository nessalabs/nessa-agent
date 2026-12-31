import "../protocol/product-shapes-at-once.js"
import { describe, expect, it } from "vitest"
import fixtures from "../../../../protocol/product/fixtures.json"
import { clientFollows } from "./client-follows.js"
import { followed } from "./testing/followed.js"

const sessionId = "00000000-0000-4000-8000-000000000001"
const event = (fields: object) => ({ id: "one", ...fields })
const state = (status: string) => event({ kind: "state.changed", turnId: "t", status })

describe("following a chat's events", () => {
  it("[FOLLOW-035|test|read-in-the-client] asks from the first event for some kinds and gives each once", async () => {
    const { connection, follower } = followed()
    const events = clientFollows(follower).sessions.follow(sessionId, {
      from: "first",
      kinds: ["turn.ended", "state.changed"],
    })
    const first = events.next()
    expect(connection.sends).toMatchObject([
      {
        method: "sessions.follow",
        params: {
          followId: "f1",
          sessionId,
          from: "first",
          kinds: ["turn.ended", "state.changed"],
        },
      },
    ])
    const changes = [fixtures.SessionEvent, state("queued"), state("stop_requested")]
    changes.forEach((change, at) =>
      connection.say("changed", {
        followId: "f1",
        change,
        place: `p${at}`,
        ...(at === 0 ? { whole: true } : {}),
        ...(at < changes.length - 1 ? { more: true } : {}),
      }),
    )
    const given = [(await first).value, (await events.next()).value]
    expect(given.flatMap((step) => step?.changes ?? [])).toEqual(changes)
    expect(given.map((step) => step?.place)).toEqual(["p0", "p2"])
    await events.return()
  })

  for (const fields of [
    { kind: "turn.ended" },
    { kind: "turn.ended", turnId: "t", status: "settled" },
    { kind: "turn.started", turnId: "t", status: "settled" },
    { kind: "tool.updated", toolId: "tool" },
    { kind: "tool.updated", turnId: "t", toolId: "tool", outcome: "completed" },
    { kind: "state.changed", status: "opened", turnId: "t" },
    { kind: "state.changed", status: "queued", turnId: "t", outcome: "failed" },
    { kind: "future.unknown" },
  ])
    it(`[FOLLOW-035|test|read-in-the-client] throws what contradicts itself: ${JSON.stringify(fields)}`, async () => {
      const { connection, follower } = followed()
      const next = clientFollows(follower).sessions.follow(sessionId).next()
      const change = event(fields)
      connection.say("changed", { followId: "f1", whole: true, place: "p", change })
      await expect(next).rejects.toThrow()
    })
})

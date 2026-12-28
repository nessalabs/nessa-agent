import { ConnectionFollows } from "../../application/connection-follows.js"
import { FakeConnection } from "../../ports/testing/fake-connection.js"
import { ManualClock } from "../../ports/testing/manual-clock.js"

export function followed() {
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
  return { connection, follower }
}

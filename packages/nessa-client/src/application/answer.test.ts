import "../protocol/product-shapes-at-once.js"
import { describe, expect, it } from "vitest"
import { clientFollows } from "../presentation/client-follows.js"
import { followed } from "../presentation/testing/followed.js"
import type { AnswerOptions } from "./answer.js"

const turn = { sessionId: "00000000-0000-4000-8000-000000000001", turnId: "t" }
const end = { state: "ended", turnId: "u", outcome: "completed" }

function asked(options?: AnswerOptions) {
  const { connection, follower } = followed()
  const answer = clientFollows(follower).sessions.answer(turn, options)
  const tell = (change: object, more = false, whole = true) =>
    connection.say("changed", {
      followId: "f1",
      change,
      ...(whole && { whole }),
      ...(more && { more }),
    })
  return { connection, answer, tell }
}

const settled = () => new Promise((resolve) => setTimeout(resolve))

describe("getting an agent's answer", () => {
  it("[ANSWER-004|test|the-client-waits-for-the-answer] follows one turn and joins the parts of its text", async () => {
    const { connection, answer, tell } = asked()
    expect(connection.sends).toMatchObject([
      { method: "turns.followView", params: { followId: "f1", ...turn } },
    ])
    tell({ state: "working" })
    await settled()
    tell({ ...end, text: "one " }, true)
    await settled()
    tell({ ...end, text: "two " }, true, false)
    tell({ ...end, text: "three" }, false, false)
    expect(await answer).toEqual({
      turnId: "u",
      outcome: "completed",
      text: "one two three",
    })
    expect(connection.sends.map(({ method }) => method)).toEqual([
      "turns.followView",
      "stop",
    ])
  })

  it("[ANSWER-004|test|the-client-waits-for-the-answer] starts the text over when it is told anew", async () => {
    const { answer, tell } = asked()
    tell({ ...end, text: "cut o" }, true)
    await settled()
    tell({ ...end, text: "whole" })
    expect(await answer).toMatchObject({ text: "whole" })
  })

  it("[ANSWER-004|test|the-client-waits-for-the-answer] an agent that said nothing has no text", async () => {
    const { answer, tell } = asked()
    tell({ ...end, outcome: "cancelled" })
    expect(await answer).toEqual({ turnId: "u", outcome: "cancelled", text: undefined })
  })

  it("[ANSWER-004|test|the-client-tells-who-is-waited-for] tells each new state once", async () => {
    const states: string[] = []
    const { answer, tell } = asked({ onState: (state) => states.push(state) })
    for (const state of ["working", "working", "waiting_for_person", "working"]) {
      tell({ state })
      await settled()
    }
    tell(end)
    await answer
    expect(states).toEqual(["working", "waiting_for_person", "working"])
  })

  it("[ANSWER-004|test|the-client-stops-waiting] a signal ends the wait with its reason and only the follow", async () => {
    const stop = new AbortController()
    const { connection, answer, tell } = asked({ signal: stop.signal })
    tell({ state: "working" })
    await settled()
    stop.abort(new Error("enough"))
    await expect(answer).rejects.toThrow("enough")
    expect(connection.sends.map(({ method }) => method)).toEqual([
      "turns.followView",
      "stop",
    ])
    const never = asked({ signal: stop.signal })
    await expect(never.answer).rejects.toThrow("enough")
    expect(never.connection.sends).toEqual([])
  })

  it("[ANSWER-004|test|the-client-waits-for-the-answer] throws what can't be followed", async () => {
    const { connection, answer } = asked()
    connection.say("ended", {
      followId: "f1",
      again: false,
      refusal: { code: "turn_not_found" },
    })
    await expect(answer).rejects.toMatchObject({ code: "turn_not_found" })
  })

  for (const change of [
    { state: "ended", turnId: "u" },
    { state: "working", text: "early" },
    { state: "working", turnId: "u", outcome: "completed" },
  ])
    it(`[ANSWER-004|test|the-client-waits-for-the-answer] throws what contradicts itself: ${JSON.stringify(change)}`, async () => {
      const { answer, tell } = asked()
      tell(change)
      await expect(answer).rejects.toThrow()
    })
})

import { expect, it } from "vitest"
import { followUpDelivery, followUpProblem, retriedFollowUp } from "./follow-up"
import type { TurnMessage } from "./transcript"

const row = (
  id: string,
  state: "waiting" | "sending" | "failed",
  text = "Keep it",
  followUpOf = "ask-1",
) =>
  ({
    id,
    role: "user",
    parts: [{ kind: "text", text }],
    followUpOf,
    delivery: { state },
  }) as unknown as TurnMessage

const retry = (outbox: readonly TurnMessage[], over: object = {}) =>
  retriedFollowUp({
    outbox,
    delivered: [],
    last: undefined,
    askId: "ask-1",
    text: "Keep it",
    ...over,
  })

it("[DHLP-012|model|change-retries-under-its-own-id] a failed change is sent again under its own id, whoever is asking", () => {
  expect(retry([row("m1", "failed")])).toEqual({ id: "m1", delivered: false })
  expect(retry([row("m1", "failed", "Something else")])).toBeUndefined()
  expect(retry([row("m1", "failed", "Keep it", "ask-2")])).toBeUndefined()
  expect(retry([row("m1", "waiting")])).toBeUndefined()
})

it("[DHLP-012|model|change-retries-under-its-own-id] a change the chat already holds is not sent again", () => {
  const last = { id: "m1", text: "Keep it" }
  expect(retry([], { last, delivered: [{ id: "m1" }] })).toEqual({
    id: "m1",
    delivered: true,
  })
  expect(retry([], { last, delivered: [{ id: "m0" }] })).toBeUndefined()
  expect(
    retry([], { last: { id: "m1", text: "Undo it" }, delivered: [{ id: "m1" }] }),
  ).toBeUndefined()
})

it("[DHLP-012|model|change-says-why-not] this window's own change says how it is going, and any other only until then", () => {
  const rows = [row("m1", "failed"), row("m2", "waiting")]
  expect(followUpDelivery([], "ask-1", undefined)).toBeUndefined()
  expect(followUpDelivery(rows, "ask-1", undefined)?.state).toBe("waiting")
  expect(followUpDelivery(rows, "ask-2", undefined)).toBeUndefined()
  expect(followUpDelivery(rows, "ask-1", "m1")?.state).toBe("failed")
  expect(followUpDelivery([row("m1", "failed")], "ask-1", "m2")).toBeUndefined()
})

it("[DHLP-012|model|change-says-why-not] only a lost answer is unconfirmed", () => {
  expect(followUpProblem("not-waiting")).toBe("gone")
  expect(followUpProblem("unavailable")).toBe("unconfirmed")
  expect(followUpProblem("signed-out")).toBe("refused")
})

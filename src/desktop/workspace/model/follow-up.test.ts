import { expect, it } from "vitest"
import { followUpWaiting, retriedFollowUp } from "./follow-up"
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

it("[DHLP-012|model|change-retries-under-its-own-id] the newest change to a decision says how it is going", () => {
  expect(followUpWaiting([], "ask-1")).toBeUndefined()
  expect(followUpWaiting([row("m1", "failed"), row("m2", "waiting")], "ask-1")).toBe(
    "waiting",
  )
  expect(followUpWaiting([row("m1", "waiting")], "ask-2")).toBeUndefined()
})

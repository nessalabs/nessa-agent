import "../protocol/product-shapes-at-once.js"
import { codesListed } from "../domain/method-rules.js"
import { expect, it } from "vitest"
import type { Ending, Part } from "../domain/model/follow.js"
import { FakeFollowGateway } from "../ports/follow-link-fake.js"
import { NessaConnectionClosedError } from "../ports/connection-closed-error.js"
import { NessaRequestTooLargeError } from "../ports/request-too-large-error.js"
import { FakeConnection, home } from "../ports/testing/fake-connection.js"
import { followLinkContract } from "../ports/testing/follow-link-contract.js"
import { ManualClock } from "../ports/testing/manual-clock.js"
import { checkedEvent } from "../protocol/product-shape.js"
import { CallFailed, Refusal } from "./call-errors.js"
import {
  ConnectionFollows,
  type FollowChanged,
  type FollowEnded,
} from "./connection-follows.js"

const LIMIT_MS = 30_000

function fixture() {
  const connection = new FakeConnection()
  const clock = new ManualClock()
  const follows = new ConnectionFollows({
    connection,
    clock,
    chance: () => 1,
    listsCode: codesListed({ "numbers.follow": ["follow_limit_reached"] }, [
      "not_allowed",
    ]),
    answerWithinMs: LIMIT_MS,
    words: { changed: "follows.changed", ended: "follows.ended", stop: "follows.stop" },
    readChanged: (payload) => checkedEvent("follows.changed", payload) as FollowChanged,
    readEnded: (payload) => checkedEvent("follows.ended", payload) as FollowEnded,
  })
  const call = {
    method: "numbers.follow",
    params: { of: "all" },
    read: (change: unknown) => {
      if (typeof change !== "number") throw new TypeError("not a number")
      return change
    },
  }
  const asked = (method: string) =>
    connection.sends.filter((send) => send.method === method)
  const idOf = ({ params }: { params: unknown }) =>
    (params as { followId: string }).followId
  const opens = () => asked("numbers.follow")
  const tell = (part: object, open = opens().length - 1) =>
    connection.say("follows.changed", { followId: idOf(opens()[open]), ...part })
  const end = (ending: object, open = opens().length - 1) =>
    connection.say("follows.ended", { followId: idOf(opens()[open]), ...ending })
  const stopped = () => asked("follows.stop").map(idOf)
  const nothingLeft = () => {
    expect(connection.watchers.size).toBe(0)
    expect(clock.waiting).toBe(0)
  }
  return {
    connection,
    clock,
    follows,
    call,
    opens,
    idOf,
    tell,
    end,
    stopped,
    nothingLeft,
  }
}

followLinkContract("The link on a connection", () => {
  const { connection, clock, follows, call, opens, idOf, tell, end, stopped } = fixture()
  const ended = new Set<number>()
  return {
    link: follows.link(call),
    down: () => connection.drop(),
    up: () => connection.become(home),
    closeForGood: () => connection.become("closed"),
    opened: () => opens().map(({ params }) => (params as { after?: string }).after),
    serves: () =>
      opens().filter((open, at) => !ended.has(at) && !stopped().includes(idOf(open)))
        .length,
    answer: () => connection.answer({}, connection.sends.indexOf(opens().at(-1)!) + 1),
    tell,
    end: (ending: Ending<{ readonly code: string }>, open = opens().length - 1) => {
      ended.add(open)
      const refusal = ending.again
        ? ending.code && { code: ending.code }
        : { code: ending.refusal.code }
      end({ again: ending.again, ...(refusal && { refusal }) }, open)
    },
    waitTooLong: () => clock.advance(LIMIT_MS),
  }
})

followLinkContract("The pretend link", () => {
  const gateway = new FakeFollowGateway()
  const answered = new Set<unknown>()
  const at = (open?: number) =>
    open === undefined ? gateway.newest() : gateway.opened[open].open
  const to = (open: number | undefined) => gateway.served.get(at(open) ?? -1)
  return {
    link: gateway,
    down: () => gateway.connect(false),
    up: () => gateway.connect(true),
    closeForGood: () => gateway.giveUp({ code: "closed" }),
    opened: () => gateway.opened.map(({ after }) => after),
    serves: () => gateway.served.size,
    answer: () => answered.add(to(undefined)),
    tell: (part: Part<number>, open) => to(open)?.part(part),
    end: (ending, open) => {
      const heard = to(open)
      gateway.served.delete(at(open) ?? -1)
      heard?.ended(ending)
    },
    waitTooLong: async () => {
      for (const [open, heard] of [...gateway.served]) {
        if (answered.has(heard)) continue
        gateway.served.delete(open)
        heard.unanswered()
      }
    },
  }
})

it("[FOLLOW-024|test|on-from-the-last-place] follows across a lost connection from the last place taken, and stops with the loop", async () => {
  const { connection, follows, call, opens, tell, stopped, idOf, nothingLeft } = fixture()
  const loop = follows.follow(call)
  const first = loop.next()
  tell({ change: 7, place: "p7", whole: true })
  expect((await first).value).toEqual({
    start: true,
    changes: [7],
    more: false,
    place: "p7",
  })
  connection.drop()
  connection.become(home)
  const second = loop.next()
  tell({ change: 8, place: "p8" })
  expect((await second).value).toEqual({
    start: false,
    changes: [8],
    more: false,
    place: "p8",
  })
  await loop.return()
  expect(opens().map(({ params }) => params)).toEqual([
    { of: "all", followId: idOf(opens()[0]) },
    { of: "all", followId: idOf(opens()[1]), after: "p7" },
  ])
  expect(stopped()).toEqual([idOf(opens()[1])])
  nothingLeft()
})

const thrown = async (fail: (f: ReturnType<typeof fixture>) => void) => {
  const made = fixture()
  const next = made.follows.follow(made.call).next()
  fail(made)
  const error = await next.then(
    () => undefined,
    (error: unknown) => error,
  )
  made.nothingLeft()
  return { error, ...made }
}

it("[FOLLOW-024|test|turned-down] throws an open that was turned down, with what the method says about its code", async () => {
  for (const [code, listed] of [
    ["follow_limit_reached", true],
    ["not_allowed", true],
    ["other", false],
  ] as const) {
    const { error, stopped } = await thrown(({ connection }) =>
      connection.refuse(code, { details: { most: 64 } }),
    )
    expect(error).toBeInstanceOf(Refusal)
    expect(error).toMatchObject({
      method: "numbers.follow",
      code,
      listed,
      applied: "no",
      details: { most: 64 },
    })
    expect(stopped()).toEqual([])
  }
})

it("[FOLLOW-024|test|refused] throws the refusal that ended a follow, and says so when it has no reason", async () => {
  const refused = await thrown(({ end }) =>
    end({ again: false, refusal: { code: "not_allowed", details: { by: "rule" } } }),
  )
  expect(refused.error).toMatchObject({
    code: "not_allowed",
    listed: true,
    details: { by: "rule" },
  })
  const silent = await thrown(({ end }) => end({ again: false }))
  expect(silent.error).toBeInstanceOf(Refusal)
  expect((silent.error as Refusal).message).toContain("without a reason")
})

it("[FOLLOW-024|test|unreadable] throws what it cannot read and lets the gateway stop", async () => {
  for (const part of [{ change: "seven" }, { change: 7, whole: "yes" }]) {
    const { error, stopped } = await thrown(({ tell }) => tell(part))
    expect(error).toBeInstanceOf(TypeError)
    expect(stopped()).toHaveLength(1)
  }
  const ended = await thrown(({ end }) => end({ again: "maybe" }))
  expect(ended.error).toBeInstanceOf(TypeError)
})

it("[FOLLOW-024|test|closed-or-too-large] throws when the client closes and when an open is too large to send", async () => {
  const closed = await thrown(({ connection }) => connection.become("closed"))
  expect(closed.error).toMatchObject({ reason: "not_connected", applied: "no" })
  expect(closed.error).toBeInstanceOf(CallFailed)
  const made = fixture()
  made.connection.nextSend = {
    type: "not_sent",
    reason: "too_large",
    error: new NessaRequestTooLargeError("numbers.follow", 1),
  }
  await expect(made.follows.follow(made.call).next()).rejects.toMatchObject({
    reason: "too_large",
  })
  made.nothingLeft()
})

it("[FOLLOW-024|test|not-sent] opens again after a pause when an open could not be sent", async () => {
  const { connection, clock, follows, call, opens, tell } = fixture()
  connection.nextSend = {
    type: "not_sent",
    reason: "not_connected",
    error: new NessaConnectionClosedError(1006, ""),
  }
  const next = follows.follow(call).next()
  expect(opens()).toHaveLength(1)
  await clock.advance(1_000)
  expect(opens()).toHaveLength(2)
  tell({ change: 1, whole: true })
  expect((await next).value).toEqual({ start: true, changes: [1], more: false })
})

it("[FOLLOW-024|test|sending-throws] throws what sending throws, and leaves nothing", async () => {
  const { connection, follows, call, nothingLeft } = fixture()
  connection.nextSend = new Error("cannot be written")
  await expect(follows.follow(call).next()).rejects.toThrow("cannot be written")
  nothingLeft()
})

it("[FOLLOW-024|test|strange-events] ignores events that name no open follow", () => {
  const { connection, follows, call, tell } = fixture()
  void follows.follow(call).next()
  for (const payload of [undefined, null, 1, {}, { followId: 1 }, { followId: "f9" }])
    for (const event of ["follows.changed", "follows.ended"])
      connection.say(event, payload)
  tell({ change: 1 })
})

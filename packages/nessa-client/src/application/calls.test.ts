import { readdirSync, readFileSync } from "node:fs"
import { describe, expect, it, vi } from "vitest"
import { codesListed, type MethodTable } from "../domain/method-rules.js"
import { MAX_SENDS } from "../domain/model/call.js"
import { NessaConnectionClosedError } from "../ports/connection-closed-error.js"
import { NessaRequestTooLargeError } from "../ports/request-too-large-error.js"
import { RetryableConnectError } from "../ports/retryable-connect-error.js"
import type { ProductMethods } from "../generated/product-methods.js"
import type { CallOptions, Requester } from "../ports/requester.js"
import { countedIds } from "../ports/testing/counted-ids.js"
import { FakeConnection, home } from "../ports/testing/fake-connection.js"
import { ManualClock } from "../ports/testing/manual-clock.js"
import { CallFailed, Refusal, refusalTest } from "./call-errors.js"
import { Calls } from "./calls.js"

type Sample = {
  "group.read": { params: { groupId: string }; result: { name: string } }
  "groups.rename": {
    params: { groupId: string; name: string }
    requestId: true
    result: { revision: number }
    errors: "name_taken" | "group_not_found"
  }
  "group.leave": { params: { groupId: string }; result: Record<string, never> }
  "group.count": { params: Record<string, never>; result: number }
}
type Shared = "not_allowed" | "busy"

const rules: MethodTable = {
  "group.read": { changes: false, repeat: "safe", requestId: false },
  "groups.rename": {
    changes: true,
    repeat: "remembered",
    requestId: true,
  },
  "group.leave": { changes: true, repeat: "once", requestId: false },
}
const isRefusal = refusalTest<Sample, Shared>()
const TIME_LIMIT = 1_000
const waits: Record<string, number> = { "group.count": 5_000, "group.leave": 10 }

const readable = (_method: string, payload: unknown, _sent: unknown) => {
  if (payload === "garbled") throw new TypeError("not an answer")
  return payload
}

function client(connection = new FakeConnection(), readAnswer = readable) {
  const clock = new ManualClock()
  const calls = new Calls<Sample>({
    connection,
    clock,
    ids: countedIds(),
    rules,
    listsCode: codesListed({ "groups.rename": ["name_taken", "group_not_found"] }, [
      "not_allowed",
      "busy",
    ]),
    timeoutMs: TIME_LIMIT,
    longestWait: (method) => waits[method],
    readAnswer,
  })
  const rename = (options?: CallOptions) =>
    calls.request("groups.rename", { groupId: "g", name: "New" }, options)
  const leave = (options?: Omit<CallOptions, "requestId">) =>
    calls.request("group.leave", { groupId: "g" }, options)
  const nothingLeft = () => {
    expect(clock.waiting).toBe(0)
    expect(connection.watchers.size).toBe(0)
  }
  return { connection, clock, calls, rename, leave, nothingLeft }
}

const failure = async (call: Promise<unknown>) => {
  const error = await call.then(
    () => undefined,
    (thrown: unknown) => thrown,
  )
  if (!(error instanceof CallFailed))
    throw new Error("the call did not fail", { cause: error })
  return error
}
const refusal = async (call: Promise<unknown>) => {
  const error = await call.then(
    () => undefined,
    (thrown: unknown) => thrown,
  )
  if (!(error instanceof Refusal))
    throw new Error("the call was not refused", { cause: error })
  return error
}

function watchedSignal() {
  const stop = new AbortController()
  let listening = 0
  const add = stop.signal.addEventListener.bind(stop.signal)
  const remove = stop.signal.removeEventListener.bind(stop.signal)
  vi.spyOn(stop.signal, "addEventListener").mockImplementation(
    (...given: Parameters<typeof add>) => {
      listening += 1
      add(...given)
    },
  )
  vi.spyOn(stop.signal, "removeEventListener").mockImplementation(
    (...given: Parameters<typeof remove>) => {
      listening -= 1
      remove(...given)
    },
  )
  return { stop, signal: stop.signal, listening: () => listening }
}

const elsewhere = { ...home, gatewayId: "another" }

describe("a call over a connection that can be lost", () => {
  it("answers with what the gateway said and leaves nothing behind", async () => {
    const { connection, calls, nothingLeft } = client()
    const asked = calls.request("group.read", { groupId: "g" })
    expect(connection.sends).toMatchObject([
      { method: "group.read", params: { groupId: "g" } },
    ])
    connection.answer({ name: "Group" })
    await expect(asked).resolves.toEqual({ name: "Group" })
    nothingLeft()
  })

  it("[CALL-005|test|repeats-with-the-same-id] sends the same request again on the next connection", async () => {
    const { connection, rename, nothingLeft } = client()
    const renamed = rename()
    connection.become("not_connected")
    connection.lose()
    expect(connection.sends).toHaveLength(1)
    connection.become({ ...home })
    expect(connection.sends).toHaveLength(2)
    expect(connection.sends[1].params).toEqual({
      groupId: "g",
      name: "New",
      requestId: "request-1",
    })
    expect(connection.sends[1].params).toEqual(connection.sends[0].params)
    connection.answer({ revision: 2 })
    await expect(renamed).resolves.toEqual({ revision: 2 })
    nothingLeft()
  })

  it("repeats at once when the next connection is up before the loss is heard", async () => {
    const { connection, rename, nothingLeft } = client()
    const renamed = rename()
    connection.become("not_connected")
    connection.become(home)
    expect(connection.sends).toHaveLength(1)
    connection.lose()
    expect(connection.sends).toHaveLength(2)
    connection.answer({ revision: 2 })
    await expect(renamed).resolves.toEqual({ revision: 2 })
    nothingLeft()
  })

  it("[CALL-005|test|uses-the-callers-id] keeps the id the caller chose", async () => {
    const { connection, rename } = client()
    const renamed = rename({ requestId: "mine" })
    expect(connection.sends[0].params).toMatchObject({ requestId: "mine" })
    connection.answer({ revision: 1 })
    await renamed
  })

  it("sends no request id with a method that takes none", async () => {
    const { connection, leave } = client()
    // @ts-expect-error: this method has no id of its own
    const left = leave({ requestId: "mine" })
    expect(connection.sends[0].params).toEqual({ groupId: "g" })
    connection.answer({})
    await left
  })

  it("[CALL-005|test|once-is-not-repeated] fails after one loss when a repeat could do it twice", async () => {
    const { connection, leave, nothingLeft } = client()
    const left = leave()
    connection.lose()
    expect(await failure(left)).toMatchObject({
      reason: "lost",
      applied: "unknown",
      runId: "run-1",
      method: "group.leave",
    })
    expect(connection.sends).toHaveLength(1)
    nothingLeft()
  })

  it("[CALL-005|test|no-contract-entry] sends a method without rules once and says it may have happened", async () => {
    const { connection, calls } = client()
    // @ts-expect-error: this method has no id of its own
    const counted = calls.request("group.count", {}, { requestId: "mine" })
    expect(connection.sends[0].params).toEqual({})
    connection.lose()
    expect(await failure(counted)).toMatchObject({ reason: "lost", applied: "unknown" })
    expect(connection.sends).toHaveLength(1)
  })

  it("stops repeating at the bound", async () => {
    const { connection, rename, nothingLeft } = client()
    const renamed = rename()
    for (let send = 1; send <= MAX_SENDS; send++) connection.lose(send)
    expect(await failure(renamed)).toMatchObject({ reason: "lost", applied: "unknown" })
    expect(connection.sends).toHaveLength(MAX_SENDS)
    nothingLeft()
  })

  it("[CALL-005|test|cancel-before-sending] sends nothing when already cancelled", async () => {
    const { connection, rename, nothingLeft } = client()
    const reason = new Error("changed my mind")
    const failed = await failure(rename({ signal: AbortSignal.abort(reason) }))
    expect(failed).toMatchObject({ reason: "cancelled", applied: "no", cause: reason })
    expect(connection.sends).toHaveLength(0)
    nothingLeft()
  })

  it("[CALL-005|test|cancel-while-sent] ends once, and a later answer changes nothing", async () => {
    const { connection, rename, nothingLeft } = client()
    const { stop, signal, listening } = watchedSignal()
    const renamed = rename({ signal })
    stop.abort()
    connection.answer({ revision: 2 })
    expect(await failure(renamed)).toMatchObject({
      reason: "cancelled",
      applied: "unknown",
    })
    expect(connection.sends[0].forgotten).toBe(true)
    expect(listening()).toBe(0)
    nothingLeft()
  })

  it("[CALL-005|test|cancel-while-waiting] sends nothing more", async () => {
    const { connection, rename, nothingLeft } = client()
    const stop = new AbortController()
    const renamed = rename({ signal: stop.signal })
    connection.become("not_connected")
    connection.lose()
    stop.abort()
    connection.become(home)
    expect(await failure(renamed)).toMatchObject({
      reason: "cancelled",
      applied: "unknown",
    })
    expect(connection.sends).toHaveLength(1)
    nothingLeft()
  })

  it("[CALL-005|test|time-limit-covers-repeats] counts waiting and repeating as one", async () => {
    const { connection, clock, rename, nothingLeft } = client()
    const renamed = rename()
    await clock.advance(400)
    connection.become("not_connected")
    connection.lose()
    await clock.advance(400)
    connection.become(home)
    expect(connection.sends).toHaveLength(2)
    const failed = failure(renamed)
    await clock.advance(199)
    expect(clock.waiting).toBe(1)
    await clock.advance(1)
    expect(await failed).toMatchObject({
      reason: "timed_out",
      applied: "unknown",
      runId: "run-2",
    })
    nothingLeft()
  })

  it("takes the caller's own time limit, however long", async () => {
    const { clock, calls, nothingLeft } = client()
    const soon = failure(calls.request("group.read", { groupId: "g" }, { timeoutMs: 5 }))
    await clock.advance(5)
    expect(await soon).toMatchObject({ reason: "timed_out", applied: "no" })
    const long = failure(
      calls.request("group.read", { groupId: "g" }, { timeoutMs: Infinity }),
    )
    await clock.advance(2 ** 31 - 2)
    expect(clock.waiting).toBe(1)
    await clock.advance(1)
    await long
    nothingLeft()
  })

  it("[GROUPS-004|test|waits-for-the-method] waits as long as the method may take", async () => {
    const { clock, calls, nothingLeft } = client()
    const counted = failure(calls.request("group.count", {}))
    await clock.advance(4_999)
    expect(clock.waiting).toBe(1)
    await clock.advance(1)
    expect(await counted).toMatchObject({ reason: "timed_out" })
    nothingLeft()
  })

  it("[GROUPS-004|test|configured-longer] keeps a longer configured limit", async () => {
    const { clock, leave, nothingLeft } = client()
    const left = failure(leave())
    await clock.advance(TIME_LIMIT - 1)
    expect(clock.waiting).toBe(1)
    await clock.advance(1)
    expect(await left).toMatchObject({ reason: "timed_out" })
    nothingLeft()
  })

  it("[GROUPS-004|test|caller-decides] takes the caller's limit over the method's", async () => {
    const { clock, calls, nothingLeft } = client()
    const counted = failure(calls.request("group.count", {}, { timeoutMs: 5 }))
    await clock.advance(5)
    expect(await counted).toMatchObject({ reason: "timed_out" })
    nothingLeft()
  })

  it.each([
    ["gateway", elsewhere],
    ["organization", { ...home, organizationId: "another" }],
    ["person", { ...home, principalId: "another" }],
  ])(
    "[CALL-005|test|another-gateway] never repeats to another %s",
    async (_what, peer) => {
      const { connection, rename, nothingLeft } = client()
      const renamed = rename()
      connection.become("not_connected")
      connection.lose()
      connection.become(peer)
      expect(await failure(renamed)).toMatchObject({ reason: "lost", applied: "unknown" })
      expect(connection.sends).toHaveLength(1)
      nothingLeft()
    },
  )

  it("[CALL-005|test|closed-for-good] stops waiting when nothing will connect again", async () => {
    const { connection, rename, nothingLeft } = client()
    const renamed = rename()
    connection.become("not_connected")
    connection.lose()
    connection.become("closed")
    expect(await failure(renamed)).toMatchObject({ reason: "lost", applied: "unknown" })
    nothingLeft()
  })

  it.each(["not_connected", "closed"] as const)(
    "[CALL-005|test|not-connected] fails at once when the connection is %s",
    async (status) => {
      const { connection, rename, nothingLeft } = client(new FakeConnection(status))
      const failed = await failure(rename())
      expect(failed).toMatchObject({ reason: "not_connected", applied: "no" })
      expect(failed.runId).toBeUndefined()
      expect(connection.sends).toHaveLength(0)
      nothingLeft()
    },
  )

  it("fails with no when the first send never left", async () => {
    const { connection, rename, nothingLeft } = client()
    const error = new RetryableConnectError("closing")
    connection.nextSend = { type: "not_sent", reason: "not_connected", error }
    expect(await failure(rename())).toMatchObject({
      reason: "not_connected",
      applied: "no",
      cause: error,
    })
    nothingLeft()
  })

  it("repeats again when a repeat never left", async () => {
    const { connection, rename, nothingLeft } = client()
    const renamed = rename()
    connection.nextSend = {
      type: "not_sent",
      reason: "not_connected",
      error: new RetryableConnectError("closing"),
    }
    connection.lose()
    expect(connection.sends).toHaveLength(3)
    connection.answer({ revision: 2 })
    await expect(renamed).resolves.toEqual({ revision: 2 })
    nothingLeft()
  })

  it("names and forgets the last send, also after one that never left", async () => {
    const { connection, rename } = client()
    const stop = new AbortController()
    const renamed = rename({ signal: stop.signal })
    connection.nextSend = {
      type: "not_sent",
      reason: "not_connected",
      error: new RetryableConnectError("closing"),
    }
    connection.lose()
    stop.abort()
    expect((await failure(renamed)).runId).toBe("run-3")
    expect(connection.sends.map((send) => send.forgotten)).toEqual([false, true, true])
  })

  it("[CALL-005|test|leaves-nothing-behind] gives back everything when a request can't be written", async () => {
    const { connection, rename, nothingLeft } = client()
    const { signal, listening } = watchedSignal()
    const error = new TypeError("cyclic")
    connection.nextSend = error
    await expect(rename({ signal })).rejects.toBe(error)
    expect(listening()).toBe(0)
    nothingLeft()
  })

  it("sends what it was given, whatever the caller changes afterwards", async () => {
    const { connection, calls, nothingLeft } = client()
    const params = { groupId: "g", names: ["a"] }
    const asked = calls.request("group.read", params)
    params.names.push("b")
    Object.assign(params, { groupId: params })
    connection.lose()
    expect(connection.sends.map((send) => send.params)).toEqual([
      { groupId: "g", names: ["a"] },
      { groupId: "g", names: ["a"] },
    ])
    connection.answer({ name: "Team" })
    await expect(asked).resolves.toEqual({ name: "Team" })
    nothingLeft()
  })

  it.each([0, -5, Number.NaN, -Infinity])(
    "sends nothing with a time limit of %s",
    async (timeoutMs) => {
      const { connection, rename, nothingLeft } = client()
      await expect(rename({ timeoutMs })).rejects.toBeInstanceOf(RangeError)
      expect(connection.sends).toEqual([])
      nothingLeft()
    },
  )

  it("forgets a send during which the caller cancelled", async () => {
    const { connection, leave, nothingLeft } = client()
    const stop = new AbortController()
    connection.during = () => stop.abort()
    expect(await failure(leave({ signal: stop.signal }))).toMatchObject({
      reason: "cancelled",
      applied: "unknown",
    })
    expect(connection.sends[0].forgotten).toBe(true)
    nothingLeft()
  })

  it("ignores what an earlier send still has to say", async () => {
    const { connection, rename } = client()
    const renamed = rename()
    const { hear } = connection.sends[0]
    connection.lose(1)
    hear({ type: "answered", payload: { revision: 1 } })
    hear({ type: "lost", error: new NessaConnectionClosedError(1006, "") })
    connection.answer({ revision: 2 }, 2)
    await expect(renamed).resolves.toEqual({ revision: 2 })
  })

  it("is sent only by the files that send for a caller", () => {
    const root = new URL("..", import.meta.url)
    const users = readdirSync(root, { recursive: true, encoding: "utf8" })
      .filter((name) => /\.ts$/u.test(name) && !/\.test\.ts$/u.test(name))
      .filter((name) => !name.startsWith("ports/testing/"))
      .filter((name) => /\.send\(/u.test(readFileSync(new URL(name, root), "utf8")))
    expect(users.sort()).toEqual([
      "application/calls.ts",
      "application/connection-follows.ts",
      "application/page-link.ts",
      "application/page-session.ts",
      "transport/dialed-wire.ts",
      "transport/live-feed.ts",
      "transport/web-socket-wire.ts",
      "transport/wire-session.ts",
    ])
  })
})

describe("the two errors", () => {
  it("[CALL-006|test|refusal-carries-its-facts] says why, whether it happened, and where to look", async () => {
    const { connection, rename, nothingLeft } = client()
    const renamed = rename()
    connection.refuse("name_taken", { applied: "no", details: { name: "New" } })
    const refused = await refusal(renamed)
    expect(refused).toMatchObject({
      name: "Refusal",
      method: "groups.rename",
      code: "name_taken",
      message: "refused: name_taken",
      applied: "no",
      details: { name: "New" },
      repeated: false,
      runId: "run-1",
    })
    nothingLeft()
  })

  it.each([
    ["a change the gateway says nothing about", "groups.rename", undefined, "unknown"],
    ["a change that may have happened", "groups.rename", "unknown", "unknown"],
    ["a change that did not happen", "groups.rename", "no", "no"],
    ["a read", "group.read", undefined, "no"],
  ] as const)("says for %s whether it happened", async (_what, method, applied, told) => {
    const { connection, calls } = client()
    const asked =
      method === "groups.rename"
        ? calls.request(method, { groupId: "g", name: "New" })
        : calls.request(method, { groupId: "g" })
    connection.refuse("not_allowed", { applied })
    expect((await refusal(asked)).applied).toBe(told)
  })

  it("doubts a refused repeat, because the first send may have done it, and says that it was a repeat", async () => {
    const { connection, rename } = client()
    const renamed = rename()
    connection.lose()
    connection.refuse("name_taken", { applied: "no" })
    expect(await refusal(renamed)).toMatchObject({
      applied: "unknown",
      repeated: true,
      runId: "run-2",
    })
  })

  it("[CALL-006|test|failure-says-why] names the method and keeps the cause", async () => {
    const { connection, leave } = client()
    const left = leave()
    connection.lose()
    const failed = await failure(left)
    expect(failed.name).toBe("CallFailed")
    expect(failed.message).toBe("group.leave failed (lost)")
    expect(failed.cause).toMatchObject({ name: "NessaConnectionClosedError" })
  })

  it("[CALL-006|test|is-refusal-narrows] tells a refusal of the method named from anything else", async () => {
    const { connection, rename, leave } = client()
    const renamed = rename()
    connection.refuse("name_taken")
    const refused = await refusal(renamed)
    expect(isRefusal(refused, "groups.rename")).toBe(true)
    expect(isRefusal(refused, "group.leave")).toBe(false)
    const left = leave()
    connection.lose()
    expect(isRefusal(await failure(left), "group.leave")).toBe(false)
    expect(isRefusal(new Error("name_taken"), "groups.rename")).toBe(false)
    expect(isRefusal(undefined, "groups.rename")).toBe(false)
  })

  it("[CALL-006|test|unknown-code] keeps a code the contract doesn't name out of the narrowing", async () => {
    const { connection, rename, leave } = client()
    const renamed = rename()
    connection.refuse("something_new")
    const refused = await refusal(renamed)
    expect(refused.code).toBe("something_new")
    expect(isRefusal(refused, "groups.rename")).toBe(false)
    const shared = rename()
    connection.refuse("not_allowed")
    expect(isRefusal(await refusal(shared), "groups.rename")).toBe(true)
    const left = leave()
    connection.refuse("something_new")
    expect(isRefusal(await refusal(left), "group.leave")).toBe(true)
  })

  it("[CALL-006|test|unreadable-answer] says an answer it can't read may stand for work done", async () => {
    const { connection, rename, calls } = client()
    const renamed = rename()
    connection.answer("garbled")
    const failed = await failure(renamed)
    expect(failed).toMatchObject({ reason: "unreadable", applied: "unknown" })
    expect(failed.cause).toBeInstanceOf(TypeError)
    const read = calls.request("group.read", { groupId: "g" })
    connection.answer("garbled")
    expect(await failure(read)).toMatchObject({ reason: "unreadable", applied: "no" })
  })

  it("[GROUPS-007|test|as-it-was-sent] reads an answer beside what was sent, whatever the caller did since", async () => {
    const connection = new FakeConnection()
    const read = vi.fn((_method: string, payload: unknown, _sent: unknown) => payload)
    const { calls } = client(connection, read)
    const params = { groupId: "g" }
    const left = calls.request("group.leave", params)
    params.groupId = "another"
    connection.answer({})
    await left
    expect(read).toHaveBeenCalledExactlyOnceWith("group.leave", {}, { groupId: "g" })
  })

  it("[CALL-006|test|too-large] says a request over the limit did nothing", async () => {
    const { connection, rename } = client()
    const error = new NessaRequestTooLargeError("groups.rename", 70_000)
    connection.nextSend = { type: "not_sent", reason: "too_large", error }
    expect(await failure(rename())).toMatchObject({
      reason: "too_large",
      applied: "no",
      cause: error,
    })
  })
})

describe("the gateway's own methods", () => {
  const product = undefined as unknown as Requester<ProductMethods>
  const typed = (_check: () => unknown) => expect(true).toBe(true)

  it("take a request id that names something else as a field", () => {
    typed(() =>
      product.request("sessions.getNote", {
        sessionId: "c",
        ofRequestId: "earlier",
      }),
    )
    // @ts-expect-error: the id to look up is missing
    typed(() => product.request("sessions.getNote", { sessionId: "c" }))
    typed(() =>
      product.request(
        "sessions.getNote",
        { sessionId: "c", ofRequestId: "earlier" },
        // @ts-expect-error: this method has no id of its own
        { requestId: "mine" },
      ),
    )
    typed(() =>
      product.request("phones.getAuthorization", {
        ofRequestId: [1, 2],
        originalDigest: [3],
      }),
    )
  })

  it("take and answer what the contract says", () => {
    typed(async () => {
      const { items: groups, revision } = await product.request("groups.list", {})
      return product.request("groups.rename", {
        groupId: groups[0].groupId,
        name: "New",
        ifRevision: revision,
      })
    })
    // @ts-expect-error: no such field
    typed(() => product.request("groups.list", { all: true }))
    // @ts-expect-error: no such method
    typed(() => product.request("group.paint", {}))
  })
})

describe("what doesn't compile", () => {
  const { calls } = client(new FakeConnection("closed"))
  const typed = (_check: () => unknown) => expect(true).toBe(true)

  it("[CALL-007|test|wrong-method] a method the contract doesn't have", () => {
    // @ts-expect-error: unknown method
    typed(() => calls.request("group.paint", {}))
  })

  it("[CALL-007|test|wrong-field] a field that is missing, misspelled or of another type", () => {
    // @ts-expect-error: missing field
    typed(() => calls.request("group.read", {}))
    // @ts-expect-error: wrong type
    typed(() => calls.request("group.read", { groupId: 1 }))
    // @ts-expect-error: misspelled field
    typed(() => calls.request("group.read", { groupId: "g", grupId: "g" }))
    typed(() =>
      // @ts-expect-error: the id goes in the options
      calls.request("groups.rename", { groupId: "g", name: "New", requestId: "mine" }),
    )
    typed(async () => {
      const { name } = await calls.request("group.read", { groupId: "g" })
      // @ts-expect-error: name is text
      const revision: number = name
      return revision
    })
  })

  it("[CALL-007|test|wrong-code] a code the method can't give", () => {
    typed(() => {
      const error: unknown = undefined
      if (!isRefusal(error, "groups.rename")) return
      if (error.code === "name_taken" || error.code === "not_allowed") return
      // @ts-expect-error: not a code of this method
      return error.code === "issue_not_found"
    })
  })
})

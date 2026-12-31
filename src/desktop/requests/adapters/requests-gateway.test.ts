import { CallFailed, Refusal, toBase64 } from "@nessa/client/internal"
import { expect, it, vi } from "vitest"
import { gatewayChannel } from "../../workspace/adapters/gateway/gateway-views"
import { mostShownBytes } from "../model/answer"
import type { RequestText } from "../model/request"
import { readyToSend } from "../application/sendable"
import type { Ready } from "../model/to-send"
import { gatewayRequests, type RequestsClient } from "./requests-gateway"

const chat = "far:chat-1"
const runsOn = () => ({ gatewayId: "far", rawId: "chat-1" })

const readyOf = (change: Partial<RequestText> = {}): Ready => {
  const checked = readyToSend({
    method: "post",
    address: "http://127.0.0.1:3000/api/orders?x=1",
    headers: "X-One: 1\nX-One: 2",
    body: "hi",
    ...change,
  })
  if ("not" in checked) throw new Error(checked.not.why)
  return checked.ready
}

const page = (change: object = {}) => ({
  status: 200,
  headers: [],
  size: 2,
  truncated: false,
  body: toBase64(new TextEncoder().encode("ok")),
  leftOut: ["host"],
  ...change,
})

function over(calls: Record<string, unknown>) {
  let at = 0
  const client = { apiRequests: calls, window: calls } as unknown as RequestsClient
  return gatewayRequests(
    async () => client,
    { runsOn },
    () => (at += 7),
  )
}

const refusal = (code: string, applied: "no" | "unknown") =>
  new Refusal("localPages.request", code, applied, { message: code, listed: true })

it("[APITEST-005|test|sent-as-shown] sends the port, path, method, headers and body of the page", async () => {
  const requestLocalPage = vi.fn(async () => page())
  const sent = await over({ requestLocalPage }).send(chat, gatewayChannel.id, readyOf())
  expect(requestLocalPage).toHaveBeenCalledExactlyOnceWith({
    projectId: "default",
    method: "POST",
    port: 3000,
    path: "/api/orders?x=1",
    headers: [
      { name: "X-One", value: "1" },
      { name: "X-One", value: "2" },
    ],
    body: toBase64(new TextEncoder().encode("hi")),
  })
  expect(sent).toMatchObject({
    ok: true,
    value: { status: 200, milliseconds: 7, leftOut: ["host"], isCut: false },
  })
})

it("[APITEST-007|test|all-of-it-read] reads every part so its place is free, and keeps the first of it", async () => {
  const part = new Uint8Array(40_000).fill(97)
  const size = mostShownBytes + 100_000
  const readLocalPage = vi.fn(async ({ offset }: { offset: number }) => ({
    body: toBase64(part.slice(0, Math.min(part.length, size - offset))),
  }))
  const requestLocalPage = async () =>
    page({ size, body: toBase64(part), answerId: "it" })
  const sent = await over({ requestLocalPage, readLocalPage }).send(
    chat,
    "ch_abcdefghij",
    readyOf(),
  )
  if (!sent.ok) throw new Error(sent.why.why)
  expect(sent.value.body).toHaveLength(mostShownBytes)
  expect(sent.value.size).toBe(size)
  const last = readLocalPage.mock.lastCall?.[0].offset ?? 0
  expect(last + part.length).toBeGreaterThanOrEqual(size)
})

it("[APITEST-007|test|all-of-it-read] shows what came when the rest is gone", async () => {
  const sent = await over({
    requestLocalPage: async () => page({ size: 9, answerId: "it" }),
    readLocalPage: async () => {
      throw refusal("local_page_answer_gone", "no")
    },
  }).send(chat, "ch_abcdefghij", readyOf())
  expect(sent).toMatchObject({ ok: true, value: { size: 9, body: { length: 2 } } })
})

it("[APITEST-007|test|refusals] says why there is no answer", async () => {
  for (const [code, why] of [
    ["local_page_unreachable", "nothing_there"],
    ["local_page_timeout", "too_late"],
    ["local_page_port_refused", "nessas_own_port"],
    ["project_not_found", "not_allowed"],
    ["busy", "busy"],
    ["something_else", "unanswered"],
  ] as const) {
    const requestLocalPage = () => Promise.reject(refusal(code, "no"))
    expect(await over({ requestLocalPage }).send(chat, "x", readyOf())).toEqual({
      ok: false,
      why: { why, mayHaveArrived: false },
    })
  }
})

it("[APITEST-007|test|may-have-arrived] tells a request that may have arrived from one that did not leave", async () => {
  const sent = (cause: unknown) =>
    over({ requestLocalPage: () => Promise.reject(cause) }).send(chat, "x", readyOf())
  for (const [cause, why] of [
    [refusal("local_page_timeout", "unknown"), "too_late"],
    [refusal("local_page_unreachable", "unknown"), "nothing_there"],
    [new CallFailed("localPages.request", "lost", "unknown"), "unanswered"],
    [new Error("lost"), "unanswered"],
  ] as const)
    expect(await sent(cause)).toEqual({ ok: false, why: { why, mayHaveArrived: true } })
  const offline = gatewayRequests(
    () => Promise.reject(new Error("offline")),
    { runsOn },
    () => 0,
  )
  expect(await offline.send(chat, "x", readyOf())).toEqual({
    ok: false,
    why: { why: "unanswered", mayHaveArrived: false },
  })
})

it("asks for the requests of the chat, and says why it got none", async () => {
  const text = { method: "GET", address: "/", headers: "", body: "" }
  const list = vi.fn(async () => ({ items: [], hasMore: true }))
  const get = vi.fn(async () => ({ ...text, mark: "m" }))
  const source = over({ list, get })
  expect(await source.find(chat)).toEqual({
    ok: true,
    value: { requests: [], hasMore: true },
  })
  expect(list).toHaveBeenCalledWith({ sessionId: "chat-1" })
  expect(await source.read(chat, "one")).toEqual({
    ok: true,
    value: { text, mark: "m" },
  })
  const refused = (code: string) => () => Promise.reject(refusal(code, "no"))
  const why = async (code: string) => {
    const answer = await over({ get: refused(code) }).read(chat, "one")
    return answer.ok ? undefined : answer.why
  }
  expect(await why("api_request_gone")).toBe("gone")
  expect(await why("api_request_too_large")).toBe("too_large")
  expect(await why("api_requests_busy")).toBe("busy")
  expect(await why("not_allowed")).toBe("not_allowed")
  expect(await over({ list: refused("session_works_elsewhere") }).find(chat)).toEqual({
    ok: false,
    why: "unavailable",
  })
})

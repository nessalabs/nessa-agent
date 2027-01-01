import "../protocol/product-shapes-at-once.js"
import { describe, expect, it, vi } from "vitest"
import { checkedAnswer } from "../protocol/answer-rules.js"
import { NessaAnswerShapeError } from "../protocol/product-shape.js"
import { createAppRelayApi } from "./app-relay-api.js"

describe("app relay", () => {
  it("sends the method and params as given and answers what the gateway answered", async () => {
    const page = { items: [], head: { incarnation: "a", changeSeq: 0 }, more: false }
    const request = vi.fn(async () => page)
    const relay = createAppRelayApi({ request, onEvent: () => () => {} }, checkedAnswer)
    expect(await relay.call("issues.list", { projectId: "ch_abcdefgh27" })).toEqual(page)
    expect(request).toHaveBeenCalledWith("issues.list", { projectId: "ch_abcdefgh27" })
  })

  it("refuses an answer its method does not declare", async () => {
    const relay = createAppRelayApi(
      {
        request: async () => ({ unexpected: true }),
        onEvent: () => () => {},
      },
      checkedAnswer,
    )
    await expect(relay.call("issues.create", {})).rejects.toBeInstanceOf(
      NessaAnswerShapeError,
    )
  })

  it("[PAGECLIENT-011|test|relays-each-follow-event] hands on what a follow is told, with its name, until told to leave", () => {
    const heard = new Map<string, (payload: unknown) => void>()
    const relay = createAppRelayApi(
      {
        request: async () => ({}),
        onEvent: (event, handler) => {
          heard.set(event, handler)
          return () => heard.delete(event)
        },
      },
      checkedAnswer,
    )
    const told: unknown[] = []
    const leave = relay.onFollowTold((each) => told.push(each))
    const payload = { followId: "a.0.f1", place: "1" }
    heard.get("follows.changed")?.(payload)
    heard.get("follows.ended")?.({ followId: "a.0.f1", again: true })
    heard.get("follows.changed")?.({ place: "1" })
    heard.get("follows.changed")?.(null)
    expect(told).toEqual([
      { ended: false, payload },
      { ended: true, payload: { followId: "a.0.f1", again: true } },
    ])
    leave()
    expect(heard.size).toBe(0)
  })
})

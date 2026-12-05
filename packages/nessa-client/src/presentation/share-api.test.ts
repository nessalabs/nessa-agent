import { describe, expect, it } from "vitest"
import { NessaRpcError } from "../application/rpc-error.js"
import { createShareApi, shareRefusal } from "./share-api.js"

const replies: Record<string, unknown> = {
  "share.grant": { requestId: "r1", applied: true, revision: 3 },
  "share.revoke": { requestId: "r2", applied: true },
  "share.list": { shares: [], serverNowMs: 1 },
  "share.received": { shares: [], serverNowMs: 1 },
  "share.candidates": { people: [], teams: [], complete: true },
  "share.offer": { offerId: "offer-1" },
  "share.offerRevoke": {},
  "share.offers": { offers: [] },
}

function recording() {
  const asked: unknown[] = []
  const api = createShareApi({
    request: async (method: string, params: unknown) => {
      asked.push([method, params])
      return replies[method]
    },
  } as never)
  return { api, asked }
}

const resource = { kind: "conversation", id: "c1" } as const
const subject = { kind: "person", id: "kai" } as const

describe("shares", () => {
  it("sends each share method with its params", async () => {
    const { api, asked } = recording()
    await api.grant({ requestId: "r1", resource, subject, access: "read" })
    await api.revoke({ requestId: "r2", resource, subject, expectedRevision: 3 })
    await api.list(resource)
    await api.received()
    await api.received({ resource, subject })
    await api.candidates()
    await api.offer({ requestId: "o1", gatewayKey: "aa", subject })
    await api.offerRevoke("offer-1")
    await api.offers()
    await api.sentOffers()
    expect(asked).toEqual([
      ["share.grant", { requestId: "r1", resource, subject, access: "read" }],
      ["share.revoke", { requestId: "r2", resource, subject, expectedRevision: 3 }],
      ["share.list", { resource }],
      ["share.received", {}],
      ["share.received", { cursor: { resource, subject } }],
      ["share.candidates", {}],
      ["share.offer", { requestId: "o1", gatewayKey: "aa", subject }],
      ["share.offerRevoke", { offerId: "offer-1" }],
      ["share.offers", {}],
      ["share.offers", { sent: true }],
    ])
  })

  it("names a refusal it knows and nothing else", () => {
    expect(shareRefusal(new NessaRpcError("share_changed", "changed"))).toBe(
      "share_changed",
    )
    expect(shareRefusal(new NessaRpcError("something_else", "x"))).toBeUndefined()
    expect(shareRefusal(new Error("share_changed"))).toBeUndefined()
  })
})

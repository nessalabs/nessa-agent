import { describe, expect, it } from "vitest"
import { NessaRpcError } from "../application/rpc-error.js"
import { createOrgApi, orgRefusal } from "./org-api.js"

describe("org", () => {
  it("sends each org method with its params", async () => {
    const asked: unknown[] = []
    const api = createOrgApi({
      request: async (method: string, params: unknown) => {
        asked.push([method, params])
        return method === "org.keys"
          ? { organizationId: "o", organizationName: "o", keys: ["aa".repeat(32)] }
          : { statement: "s.t", untilMs: 1, serverNowMs: 0 }
      },
    } as never)
    await api.keys()
    await api.attestGateway({ gatewayKey: "aa", proof: "bb", provedAtMs: 1 })
    await api.attestSession({ gatewayKey: "aa", guestKey: "cc" })
    expect(asked).toEqual([
      ["org.keys", {}],
      ["org.attestGateway", { gatewayKey: "aa", proof: "bb", provedAtMs: 1 }],
      ["org.attestSession", { gatewayKey: "aa", guestKey: "cc" }],
    ])
  })

  it("names a refusal it knows and nothing else", () => {
    expect(orgRefusal(new NessaRpcError("no_offer", "none"))).toBe("no_offer")
    expect(orgRefusal(new NessaRpcError("share_changed", "x"))).toBeUndefined()
  })
})

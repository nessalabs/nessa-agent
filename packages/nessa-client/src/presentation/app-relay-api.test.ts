import { describe, expect, it, vi } from "vitest"
import { NessaAnswerShapeError } from "../protocol/product-shape.js"
import { createAppRelayApi } from "./app-relay-api.js"

describe("app relay", () => {
  it("sends the method and params as given and answers what the gateway answered", async () => {
    const page = { issues: [], head: { incarnation: "a", changeSeq: 0 }, more: false }
    const request = vi.fn(async () => page)
    const relay = createAppRelayApi({ request })
    expect(await relay.call("issues.list", { projectId: "ch_abcdefgh27" })).toEqual(page)
    expect(request).toHaveBeenCalledWith("issues.list", { projectId: "ch_abcdefgh27" })
  })

  it("refuses an answer its method does not declare", async () => {
    const relay = createAppRelayApi({ request: async () => ({ unexpected: true }) })
    await expect(relay.call("issues.create", {})).rejects.toBeInstanceOf(
      NessaAnswerShapeError,
    )
  })
})

import { describe, expect, it, vi } from "vitest"
import type { NessaCloudApi, NessaCloudStatus } from "@nessa/client"
import { nessaCloudGateway } from "./nessa-cloud-gateway"

describe("nessaCloudGateway", () => {
  it("forwards status, provider-scoped signIn, cancelSignIn, disconnect, and external open", async () => {
    const disconnected: NessaCloudStatus = { state: "disconnected" }
    const api: NessaCloudApi = {
      status: vi.fn(async () => disconnected),
      signIn: vi.fn(async () => disconnected),
      cancelSignIn: vi.fn(async () => disconnected),
      disconnect: vi.fn(async () => disconnected),
    }
    const open = vi.fn()
    const gateway = nessaCloudGateway(async () => ({ nessaCloud: api }), open, 1500)

    expect(gateway.pollMs).toBe(1500)
    await gateway.read()
    await gateway.signIn("apple")
    await gateway.signIn()
    await gateway.cancelSignIn()
    await gateway.disconnect()
    gateway.open("https://cloud.nessalabs.ai/desktop/enroll?state=1")

    expect(api.status).toHaveBeenCalledTimes(1)
    expect(api.signIn).toHaveBeenNthCalledWith(1, { provider: "apple" })
    expect(api.signIn).toHaveBeenNthCalledWith(2, undefined)
    expect(api.cancelSignIn).toHaveBeenCalledTimes(1)
    expect(api.disconnect).toHaveBeenCalledTimes(1)
    expect(open).toHaveBeenCalledWith("https://cloud.nessalabs.ai/desktop/enroll?state=1")
  })
})

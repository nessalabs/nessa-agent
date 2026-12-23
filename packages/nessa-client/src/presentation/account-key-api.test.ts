import { describe, expect, it, vi } from "vitest"
import { NessaRpcError } from "../application/rpc-error.js"
import { createAccountKeyApi, NessaAccountKeyError } from "./account-key-api.js"

const ready = { state: "ready", serverAccess: false }
const code = "AAAA-BBBB-CCCC-DDDD"
const device = "device_00000000000000000000000000000001"

describe("account key API", () => {
  it("sends each method with its own params", async () => {
    const request = vi.fn(async (method: string) => {
      if (method === "accountKey.status") return ready
      if (method === "accountKey.approvals") return { approvals: [] }
      if (method === "accountKey.devices") return { devices: [] }
      return { requestId: "one", status: ready }
    })
    const api = createAccountKeyApi({ request })
    const asked = { requestId: "one" }
    const approval = { ...asked, approvalId: "approval-1" }
    await api.status()
    await api.create(asked)
    await api.requestApproval(asked)
    await api.confirmRequest({ ...approval, number: "123456" })
    await api.cancelRequest(asked)
    await api.approvals()
    await api.approve({ ...approval, number: "123456" })
    await api.deny(approval)
    await api.recover({ ...asked, recoveryCode: code })
    await api.devices("after-this")
    await api.removeDevice({ ...asked, deviceId: device, code })
    await api.signOutDevice({ ...asked, deviceId: device })
    await api.replaceCode({ ...asked, code })
    await api.acceptReplaced({ ...asked, version: 2 })
    await api.setServerAccess({ ...asked, on: true, confirmed: true })
    expect(request.mock.calls).toEqual([
      ["accountKey.status", {}],
      ["accountKey.create", asked],
      ["accountKey.requestApproval", asked],
      ["accountKey.confirmRequest", { ...approval, number: "123456" }],
      ["accountKey.cancelRequest", asked],
      ["accountKey.approvals", {}],
      ["accountKey.approve", { ...approval, number: "123456" }],
      ["accountKey.deny", approval],
      ["accountKey.recover", { ...asked, recoveryCode: code }],
      ["accountKey.devices", { cursor: "after-this" }],
      ["accountKey.removeDevice", { ...asked, deviceId: device, code }],
      ["accountKey.signOutDevice", { ...asked, deviceId: device }],
      ["accountKey.replaceCode", { ...asked, code }],
      ["accountKey.acceptReplaced", { ...asked, version: 2 }],
      ["accountKey.setServerAccess", { ...asked, on: true, confirmed: true }],
    ])
  })

  it("refuses an answer that is not a status", async () => {
    const api = createAccountKeyApi({ request: async () => ({ ...ready, secret: "a" }) })
    await expect(api.status()).rejects.toThrow(NessaAccountKeyError)
  })

  it("names the refusal and never the cause's own words", async () => {
    const refused = (code: string) =>
      createAccountKeyApi({
        request: async () => {
          throw new NessaRpcError(code, "a secret detail")
        },
      }).status()
    await expect(refused("vault_locked")).rejects.toMatchObject({
      refusal: "vault_locked",
      message: "Account key refused (vault_locked)",
    })
    await expect(refused("something_else")).rejects.toMatchObject({
      refusal: undefined,
      message: "Account key unavailable",
    })
  })
})

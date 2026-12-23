import { describe, expect, it, vi } from "vitest"
import { NessaRpcError } from "../application/rpc-error.js"
import {
  createNessaCloudApi,
  NessaCloudAccountError,
  NessaCloudUsageError,
} from "./nessa-cloud-api.js"

const readStatus = (answer: unknown) =>
  createNessaCloudApi({ request: async () => answer }).status()

describe("Nessa Cloud account API", () => {
  it("dispatches status, signIn, cancelSignIn, and disconnect", async () => {
    const connected = {
      state: "connected",
      account: {
        account: "account_1",
        name: "Nessa",
        email: "nessa@nessalabs.ai",
      },
    }
    const request = vi.fn(async () => connected)
    const api = createNessaCloudApi({ request })
    await api.status()
    await api.signIn()
    await api.cancelSignIn()
    await api.disconnect()
    expect(request.mock.calls).toEqual([
      ["nessaCloud.status", {}],
      ["nessaCloud.signIn", {}],
      ["nessaCloud.cancelSignIn", {}],
      ["nessaCloud.disconnect", {}],
    ])
  })

  it("rejects malformed, secret-bearing, or contradictory status shapes", async () => {
    for (const invalid of [
      Object.create({ state: "disconnected" }),
      { state: "connected" },
      {
        state: "disconnected",
        account: { account: "account_1" },
      },
      {
        state: "connected",
        hooksAdmissionToken: "secret.sig",
        account: { account: "account_1" },
      },
      {
        state: "disconnected",
        signIn: { state: "waiting", url: "javascript:alert(1)" },
      },
      {
        state: "disconnected",
        signIn: {
          state: "waiting",
          url: "https://cloud.nessalabs.ai/device",
          cause: "denied",
        },
      },
      {
        state: "disconnected",
        signIn: {
          state: "waiting",
          url: "https://cloud.nessalabs.ai/device",
          runId: "7K2MQ4RT9XWB",
        },
      },
      {
        state: "locked",
        signIn: {
          state: "waiting",
          url: "https://cloud.nessalabs.ai/device",
        },
      },
    ]) {
      await expect(readStatus(invalid)).rejects.toThrow()
    }

    expect(
      await readStatus({
        state: "disconnected",
        signIn: {
          state: "waiting",
          url: "https://cloud.nessalabs.ai/device?state=abc",
        },
      }),
    ).toEqual({
      state: "disconnected",
      signIn: {
        state: "waiting",
        url: "https://cloud.nessalabs.ai/device?state=abc",
      },
    })
  })

  it("reads a sign-in whose address is shown to somebody else only", async () => {
    const waiting = { state: "disconnected", signIn: { state: "waiting" } }
    expect(await readStatus(waiting)).toEqual(waiting)
  })

  it("redacts untrusted RPC error details behind NessaCloudAccountError", async () => {
    const api = createNessaCloudApi({
      request: async () => {
        throw new NessaRpcError("vault_locked", "sensitive-detail", {
          secret: "sensitive-token",
        })
      },
    })
    const caught = await api.signIn().catch((err: unknown) => err)
    expect(caught).toBeInstanceOf(NessaCloudAccountError)
    expect(String(caught)).not.toContain("sensitive")
    expect(caught).toMatchObject({ refusal: "vault_locked" })
  })

  it("reads usage, and refuses an answer of another shape or a refusal by its code", async () => {
    const amount = { used: 1, limit: 2 }
    const usage = {
      account: "u1",
      needsUsername: false,
      tier: "free",
      publishing: "allowed",
      pages: amount,
      liveSeconds: amount,
      storedBytes: { used: 1 },
      publishesToday: amount,
      liveBytes: 1,
      pageBytes: 1,
      readAt: 1,
    }
    const request = vi.fn(async (): Promise<unknown> => usage)
    const api = createNessaCloudApi({ request })
    expect(await api.usage()).toEqual(usage)
    expect(request.mock.calls).toEqual([["nessaCloud.usage", {}]])

    request.mockResolvedValueOnce({ ...usage, pages: { used: -1 } })
    const misshapen = await api.usage().catch((error: unknown) => error)
    expect(misshapen).toBeInstanceOf(NessaCloudUsageError)
    expect(misshapen).toMatchObject({ refusal: undefined })

    request.mockRejectedValueOnce(
      new NessaRpcError("nessa_cloud_not_connected", "sensitive-detail"),
    )
    const refused = await api.usage().catch((error: unknown) => error)
    expect(refused).toMatchObject({ refusal: "nessa_cloud_not_connected" })
    expect(String(refused)).not.toContain("sensitive")
  })
})

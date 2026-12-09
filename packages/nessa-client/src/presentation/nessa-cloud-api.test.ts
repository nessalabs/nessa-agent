import { describe, expect, it, vi } from "vitest"
import { NessaRpcError } from "../application/rpc-error.js"
import { createNessaCloudApi, NessaCloudAccountError } from "./nessa-cloud-api.js"

const readStatus = (answer: unknown) =>
  createNessaCloudApi({ request: async () => answer }).status()

describe("Nessa Cloud account API", () => {
  it("dispatches status, signIn with optional provider, cancelSignIn, and disconnect", async () => {
    const connected = {
      state: "connected",
      account: {
        userId: "user_1",
        username: "nessa",
        email: "nessa@nessalabs.ai",
        tier: "pro",
        expiresAt: 1_800_000_000,
      },
    }
    const request = vi.fn(async () => connected)
    const api = createNessaCloudApi({ request })
    await api.status()
    await api.signIn()
    await api.signIn({ provider: "google" })
    await api.cancelSignIn()
    await api.disconnect()
    expect(request.mock.calls).toEqual([
      ["nessaCloud.status", {}],
      ["nessaCloud.signIn", {}],
      ["nessaCloud.signIn", { provider: "google" }],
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
        account: { userId: "u1", tier: "free", expiresAt: 1_800_000_000 },
      },
      {
        state: "connected",
        hooksAdmissionToken: "secret.sig",
        account: { userId: "u1", tier: "free", expiresAt: 1_800_000_000 },
      },
      {
        state: "disconnected",
        signIn: { state: "waiting", url: "javascript:alert(1)" },
      },
      {
        state: "disconnected",
        signIn: {
          state: "waiting",
          url: "https://cloud.nessalabs.ai/desktop/enroll",
          cause: "denied",
        },
      },
      {
        state: "locked",
        signIn: {
          state: "waiting",
          url: "https://cloud.nessalabs.ai/desktop/enroll",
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
          url: "https://cloud.nessalabs.ai/desktop/enroll?state=abc",
          provider: "apple",
        },
      }),
    ).toEqual({
      state: "disconnected",
      signIn: {
        state: "waiting",
        url: "https://cloud.nessalabs.ai/desktop/enroll?state=abc",
        provider: "apple",
      },
    })
  })

  it("redacts untrusted RPC error details behind NessaCloudAccountError", async () => {
    const api = createNessaCloudApi({
      request: async () => {
        throw new NessaRpcError("vault_locked", "sensitive-detail", {
          secret: "sensitive-token",
        })
      },
    })
    const caught = await api.signIn({ provider: "github" }).catch((err: unknown) => err)
    expect(caught).toBeInstanceOf(NessaCloudAccountError)
    expect(String(caught)).not.toContain("sensitive")
    expect(caught).toMatchObject({ refusal: "vault_locked" })
  })
})

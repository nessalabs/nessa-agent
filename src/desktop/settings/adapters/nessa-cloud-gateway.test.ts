import { describe, expect, it, vi } from "vitest"
import {
  NessaCloudErrorCode,
  NessaCloudSignInCause,
  NessaCloudTier,
  type NessaCloudStatus,
} from "@nessa/client/internal"
import { answeringClient } from "@nessa/client/testing"
import {
  accountLabel,
  nessaCloudDetail,
  nessaCloudErrorText,
  nessaCloudGateway,
  nessaCloudSignInFailureText,
  tierLabel,
} from "./nessa-cloud-gateway"

describe("nessaCloudGateway and presentation mappings", () => {
  it("forwards status, signIn, cancelSignIn, disconnect, and external open", async () => {
    const disconnected: NessaCloudStatus = { state: "disconnected" }
    const answered = () => disconnected
    const { calls, asked } = answeringClient({
      "nessaCloud.status": answered,
      "nessaCloud.signIn": answered,
      "nessaCloud.cancelSignIn": answered,
      "nessaCloud.disconnect": answered,
    })
    const open = vi.fn()
    const gateway = nessaCloudGateway(async () => calls, open, 1500)

    expect(gateway.pollMs).toBe(1500)
    await gateway.read()
    await gateway.signIn()
    await gateway.cancelSignIn()
    await gateway.disconnect()
    gateway.open("https://cloud.nessalabs.ai/device?state=1")

    expect(asked).toEqual([
      { method: "nessaCloud.status", params: {} },
      { method: "nessaCloud.signIn", params: {} },
      { method: "nessaCloud.cancelSignIn", params: {} },
      { method: "nessaCloud.disconnect", params: {} },
    ])
    expect(open).toHaveBeenCalledWith("https://cloud.nessalabs.ai/device?state=1")
  })

  it("formats connected account labels preferring the name, then the email, then the account", () => {
    expect(
      accountLabel({
        account: "user_1",
        name: "octo",
        email: "octo@example.com",
      }),
    ).toBe("octo")
    expect(
      accountLabel({
        account: "user_1",
        email: "octo@example.com",
      }),
    ).toBe("octo@example.com")
    expect(
      accountLabel({
        account: "user_1",
      }),
    ).toBe("user_1")
    expect(tierLabel(NessaCloudTier.Custom)).toBe("Custom")
  })

  it("maps waiting, locked, connected, and failure states to clear sentences", () => {
    const fallback = "Webhooks and device relay."
    expect(nessaCloudDetail(undefined, false, fallback)).toBe("Checking…")
    expect(nessaCloudDetail(undefined, true, fallback)).toBe(fallback)
    expect(nessaCloudDetail({ state: "locked" }, false, fallback)).toBe("Locked")
    expect(
      nessaCloudDetail(
        {
          state: "disconnected",
          signIn: {
            state: "waiting",
            url: "https://cloud.nessalabs.ai/device?state=abc",
          },
        },
        false,
        fallback,
      ),
    ).toBe("Finish in your browser.")
    expect(
      nessaCloudDetail(
        {
          state: "disconnected",
          signIn: { state: "waiting" },
        },
        false,
        fallback,
      ),
    ).toBe("A sign-in started somewhere else is waiting.")
    expect(
      nessaCloudDetail(
        {
          state: "connected",
          account: {
            account: "user_1",
            email: "dev@nessalabs.ai",
          },
        },
        false,
        fallback,
      ),
    ).toBe("Connected as dev@nessalabs.ai")
    expect(nessaCloudSignInFailureText(NessaCloudSignInCause.Denied)).toContain(
      "cancelled",
    )
    expect(nessaCloudErrorText(NessaCloudErrorCode.VaultLocked, "Fallback")).toContain(
      "Unlock Nessa",
    )
  })
})

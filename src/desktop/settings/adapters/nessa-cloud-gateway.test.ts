import { describe, expect, it, vi } from "vitest"
import {
  NessaCloudErrorCode,
  NessaCloudProvider,
  NessaCloudSignInCause,
  NessaCloudTier,
  type NessaCloudStatus,
} from "@nessa/client/internal"
import { answeringClient } from "@nessa/client/testing"
import {
  NESSA_CLOUD_PROVIDERS,
  accountLabel,
  nessaCloudDetail,
  nessaCloudErrorText,
  nessaCloudGateway,
  nessaCloudSignInFailureText,
  tierLabel,
} from "./nessa-cloud-gateway"

describe("nessaCloudGateway and presentation mappings", () => {
  it("forwards status, provider-scoped signIn, cancelSignIn, disconnect, and external open", async () => {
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
    await gateway.signIn("apple")
    await gateway.signIn()
    await gateway.cancelSignIn()
    await gateway.disconnect()
    gateway.open("https://cloud.nessalabs.ai/desktop/enroll?state=1")

    expect(asked).toEqual([
      { method: "nessaCloud.status", params: {} },
      { method: "nessaCloud.signIn", params: { provider: "apple" } },
      { method: "nessaCloud.signIn", params: {} },
      { method: "nessaCloud.cancelSignIn", params: {} },
      { method: "nessaCloud.disconnect", params: {} },
    ])
    expect(open).toHaveBeenCalledWith("https://cloud.nessalabs.ai/desktop/enroll?state=1")
  })

  it("lists Google, Apple, GitHub, and email sign-in providers in order", () => {
    expect(NESSA_CLOUD_PROVIDERS.map((entry) => entry.id)).toEqual([
      NessaCloudProvider.Google,
      NessaCloudProvider.Apple,
      NessaCloudProvider.Github,
      NessaCloudProvider.Email,
    ])
  })

  it("formats connected account labels preferring username, then email, then userId", () => {
    expect(
      accountLabel({
        userId: "user_1",
        username: "octo",
        email: "octo@example.com",
        tier: NessaCloudTier.Pro,
        expiresAt: 1_900_000_000,
      }),
    ).toBe("octo")
    expect(
      accountLabel({
        userId: "user_1",
        email: "octo@example.com",
        tier: NessaCloudTier.Free,
        expiresAt: 1_900_000_000,
      }),
    ).toBe("octo@example.com")
    expect(
      accountLabel({
        userId: "user_1",
        tier: NessaCloudTier.Max,
        expiresAt: 1_900_000_000,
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
            url: "https://cloud.nessalabs.ai/desktop/enroll?state=abc",
            provider: NessaCloudProvider.Google,
          },
        },
        false,
        fallback,
      ),
    ).toBe("Finish signing in with Google in your browser.")
    expect(
      nessaCloudDetail(
        {
          state: "disconnected",
          signIn: { state: "waiting", provider: NessaCloudProvider.Google },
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
            userId: "user_1",
            email: "dev@nessalabs.ai",
            tier: NessaCloudTier.Pro,
            expiresAt: 1_900_000_000,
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

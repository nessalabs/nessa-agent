import { describe, expect, it } from "vitest"
import {
  NESSA_CLOUD_PROVIDERS,
  accountLabel,
  nessaCloudDetail,
  nessaCloudErrorText,
  nessaCloudSignInFailureText,
  tierLabel,
} from "./nessa-cloud"

describe("Nessa Cloud settings model", () => {
  it("lists Google, Apple, GitHub, and email sign-in providers in order", () => {
    expect(NESSA_CLOUD_PROVIDERS.map((entry) => entry.id)).toEqual([
      "google",
      "apple",
      "github",
      "email",
    ])
  })

  it("formats connected account labels preferring username, then email, then userId", () => {
    expect(
      accountLabel({
        userId: "user_1",
        username: "octo",
        email: "octo@example.com",
        tier: "pro",
        expiresAt: 1_900_000_000,
      }),
    ).toBe("octo")
    expect(
      accountLabel({
        userId: "user_1",
        email: "octo@example.com",
        tier: "free",
        expiresAt: 1_900_000_000,
      }),
    ).toBe("octo@example.com")
    expect(
      accountLabel({
        userId: "user_1",
        tier: "max",
        expiresAt: 1_900_000_000,
      }),
    ).toBe("user_1")
    expect(tierLabel("custom")).toBe("Custom")
  })

  it("maps waiting, locked, connected, and failure states to clear sentences", () => {
    const fallback = "Encrypted webhooks and hosted relay on your Nessa account."
    expect(nessaCloudDetail(undefined, false, fallback)).toBe("Checking…")
    expect(nessaCloudDetail(undefined, true, fallback)).toBe(fallback)
    expect(nessaCloudDetail({ state: "locked" }, false, fallback)).toBe(
      "Unlock Nessa to read or change this connection.",
    )
    expect(
      nessaCloudDetail(
        {
          state: "disconnected",
          signIn: {
            state: "waiting",
            url: "https://cloud.nessalabs.ai/desktop/enroll?state=abc",
            provider: "google",
          },
        },
        false,
        fallback,
      ),
    ).toBe("Finish signing in with Google in your browser.")
    expect(
      nessaCloudDetail(
        {
          state: "connected",
          account: {
            userId: "user_1",
            email: "dev@nessalabs.ai",
            tier: "pro",
            expiresAt: 1_900_000_000,
          },
        },
        false,
        fallback,
      ),
    ).toBe("Connected as dev@nessalabs.ai · Pro")
    expect(nessaCloudSignInFailureText("denied")).toContain("cancelled")
    expect(nessaCloudErrorText("vault_locked", "Fallback")).toContain("Unlock Nessa")
  })
})

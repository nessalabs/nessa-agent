import { describe, expect, it, vi } from "vitest"
import {
  NessaCloudDeadLetterReason,
  NessaCloudHookProvider,
  NessaCloudHooksErrorCode,
  NessaCloudHooksStreamState,
} from "@nessa/client/internal"
import { losing, refusing } from "@nessa/client/testing"
import {
  deadLetterDetail,
  deadLetterReasonText,
  deadLetterTitle,
  githubAppConnectUrl,
  nessaCloudHooksErrorText,
  nessaCloudHooksProblem,
  nessaCloudWebhooksGateway,
  sampleCurlCommand,
  webhookProviderLabel,
  webhookRoute,
} from "./nessa-cloud-webhooks-gateway"

const CONVERSATION_ID = "11111111-1111-4111-8111-111111111111"

describe("nessaCloudWebhooksGateway", () => {
  it("maps every error code, dead-letter reason and provider", () => {
    for (const code of Object.values(NessaCloudHooksErrorCode)) {
      expect(nessaCloudHooksErrorText(code, "fallback")).not.toBe("fallback")
    }
    expect(nessaCloudHooksErrorText(undefined, "fallback")).toBe("fallback")

    for (const reason of Object.values(NessaCloudDeadLetterReason)) {
      expect(deadLetterReasonText(reason).length).toBeGreaterThan(10)
    }

    for (const provider of Object.values(NessaCloudHookProvider)) {
      expect(webhookProviderLabel(provider).length).toBeGreaterThan(2)
    }

    const app = { label: "GitHub App", provider: NessaCloudHookProvider.GithubApp }
    expect(webhookRoute(app, "Reconnect storm")).toBe("To Reconnect storm")
    expect(webhookRoute({ ...app, label: "Main repo" }, "Reconnect storm")).toBe(
      "GitHub App → Reconnect storm",
    )

    const address = "https://nessalabs.ai/_api/v1/webhooks/in/preview-address"
    expect(sampleCurlCommand(address, "deadbeef")).toContain(
      "X-Nessa-Signature: sha256=$SIG",
    )
    expect(githubAppConnectUrl(address)).toMatch(
      /\/integrations\/github#hookUrl=https%3A%2F%2Fnessalabs\.ai%2F_api/,
    )
  })

  it("tells what the gateway could not read from what it could not do", () => {
    const refused = nessaCloudHooksProblem(refusing("invalid_request"), "fallback")
    expect(refused.text).toContain("Check what you typed")
    expect(nessaCloudHooksProblem(losing(), "fallback").text).toBe("fallback")
  })

  it("names what was set aside by its webhook, or says how many were missed", () => {
    const entry = {
      deadLetterId: "one",
      count: 1,
      atSeconds: 1_750_000_000,
      reason: NessaCloudDeadLetterReason.InvalidSignature,
    }
    const provider = NessaCloudHookProvider.Stripe
    expect(deadLetterTitle({ ...entry, hookLabel: "Payments", provider })).toBe(
      "Payments",
    )
    expect(deadLetterTitle({ ...entry, provider })).toBe("Stripe")
    expect(deadLetterTitle(entry)).toBe("Unknown address")
    expect(deadLetterTitle({ ...entry, hookId: "hook_gone", count: 3 })).toBe(
      "Unknown address",
    )
    expect(deadLetterTitle({ ...entry, count: 3 })).toBe("Several addresses")
    const reason = NessaCloudDeadLetterReason.GivenUp
    expect(deadLetterTitle({ ...entry, reason })).toBe("1 webhook missed")
    expect(deadLetterTitle({ ...entry, reason, count: 12 })).toBe(
      "Up to 12 webhooks missed",
    )
    expect(deadLetterDetail({ ...entry, reason, count: 12 })).not.toContain("12")
    expect(deadLetterDetail(entry)).not.toContain("webhooks.")
    const unconfirmed = NessaCloudDeadLetterReason.TurnUnconfirmed
    expect(deadLetterDetail({ ...entry, reason: unconfirmed }, "Fix login")).toBe(
      "It may have reached Fix login. Look there before you send it again.",
    )
    expect(deadLetterDetail({ ...entry, reason: unconfirmed, count: 2 })).toBe(
      "It may have reached a chat. Look for it before you send it again. This happened to 2 webhooks.",
    )
    expect(deadLetterDetail({ ...entry, count: 3 })).toMatch(/ 3 webhooks\.$/)
  })

  it("delegates list, create, setSigningSecret, revoke, deadLetters, and dismissDeadLetter to client.nessaCloudHooks", async () => {
    const api = {
      listWebhooks: vi.fn(async () => ({
        state: "connected" as const,
        streamState: NessaCloudHooksStreamState.Live,
        hooks: [],
      })),
      createWebhook: vi.fn(async () => ({
        hook: {
          hookId: "hook_abc12",
          label: "Alerts",
          provider: NessaCloudHookProvider.Github,
          conversationId: CONVERSATION_ID,
          url: "https://nessalabs.ai/_api/v1/webhooks/in/preview-address",
          createdAt: 1_750_000_000,
          deliveredCount: 0,
          needsSigningSecret: false,
        },
        signingSecret: "a".repeat(64),
        signatureHeader: "x-hub-signature-256",
      })),
      setWebhookSigningSecret: vi.fn(async () => ({
        state: "connected" as const,
        streamState: NessaCloudHooksStreamState.Live,
        hooks: [],
      })),
      revokeWebhook: vi.fn(async () => ({
        state: "connected" as const,
        streamState: NessaCloudHooksStreamState.Idle,
        hooks: [],
      })),
      listWebhookDeadLetters: vi.fn(async () => ({ items: [] })),
      removeWebhookDeadLetter: vi.fn(async () => ({ items: [] })),
    }
    const gw = nessaCloudWebhooksGateway(async () => ({ cloud: api }) as never)
    await gw.list()
    await gw.create({
      label: "Alerts",
      provider: NessaCloudHookProvider.Github,
      sessionId: CONVERSATION_ID,
    })
    await gw.setSigningSecret("hook_1", "whsec_1234")
    await gw.revoke("hook_abc12")
    await gw.deadLetters()
    await gw.dismissDeadLetter("dl_1")

    expect(api.listWebhooks).toHaveBeenCalledOnce()
    expect(api.createWebhook).toHaveBeenCalledWith({
      label: "Alerts",
      provider: NessaCloudHookProvider.Github,
      sessionId: CONVERSATION_ID,
    })
    expect(api.setWebhookSigningSecret).toHaveBeenCalledWith({
      hookId: "hook_1",
      signingSecret: "whsec_1234",
    })
    expect(api.revokeWebhook).toHaveBeenCalledWith({ hookId: "hook_abc12" })
    expect(api.listWebhookDeadLetters).toHaveBeenCalledOnce()
    expect(api.removeWebhookDeadLetter).toHaveBeenCalledWith({ deadLetterId: "dl_1" })
  })
})

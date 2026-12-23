import { describe, expect, it, vi } from "vitest"
import {
  NessaCloudDeadLetterReason,
  NessaCloudHookProvider,
  NessaCloudHooksErrorCode,
  NessaCloudHooksStreamState,
  NessaCloudTier,
} from "@nessa/client/internal"
import {
  deadLetterReasonText,
  formatQuotaSummary,
  nessaCloudHooksErrorText,
  nessaCloudWebhooksGateway,
  sampleCurlCommand,
  webhookProviderLabel,
  webhookStreamLabel,
} from "./nessa-cloud-webhooks-gateway"

const CONVERSATION_ID = "11111111-1111-4111-8111-111111111111"

describe("nessaCloudWebhooksGateway", () => {
  it("maps every error code, dead-letter reason, provider, stream state, and quota sentence", () => {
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

    for (const state of Object.values(NessaCloudHooksStreamState)) {
      expect(webhookStreamLabel(state).length).toBeGreaterThan(3)
    }

    expect(
      formatQuotaSummary({
        tier: NessaCloudTier.Free,
        dailyIngestUsed: 14,
        dailyIngestLimit: 1000,
        dailyEgressUsedBytes: 2048,
        dailyEgressLimitBytes: 52_428_800,
        queuedEvents: 2,
        queuedEventsLimit: 250,
        queuedBytes: 1024,
        queuedBytesLimit: 10_485_760,
      }),
    ).toBe("Free plan · 14 / 1,000 events today · 2 queued")

    expect(
      sampleCurlCommand(
        "https://eu1.hooks.nessalabs.ai/hooks/whk_123",
        "deadbeef",
        NessaCloudHookProvider.Custom,
      ),
    ).toContain("X-Nessa-Signature: sha256=$SIG")
  })

  it("delegates list, create, revoke, quota, deadLetters, and dismissDeadLetter to client.nessaCloudHooks", async () => {
    const api = {
      listWebhooks: vi.fn(async () => ({
        state: "connected" as const,
        streamState: NessaCloudHooksStreamState.Live,
        hooks: [],
      })),
      createWebhook: vi.fn(async () => ({
        hook: {
          hookId: "whk_abc12",
          label: "Alerts",
          provider: NessaCloudHookProvider.Github,
          conversationId: CONVERSATION_ID,
          url: "https://eu1.hooks.nessalabs.ai/hooks/whk_abc12",
          createdAt: 1_750_000_000,
          deliveredCount: 0,
        },
        signingSecret: "a".repeat(64),
        signatureHeader: "x-hub-signature-256",
      })),
      revokeWebhook: vi.fn(async () => ({
        state: "connected" as const,
        streamState: NessaCloudHooksStreamState.Idle,
        hooks: [],
      })),
      getWebhookQuota: vi.fn(async () => ({
        tier: NessaCloudTier.Pro,
        dailyIngestUsed: 1,
        dailyIngestLimit: 20_000,
        dailyEgressUsedBytes: 100,
        dailyEgressLimitBytes: 2_147_483_648,
        queuedEvents: 0,
        queuedEventsLimit: 2_000,
        queuedBytes: 0,
        queuedBytesLimit: 104_857_600,
      })),
      listWebhookDeadLetters: vi.fn(async () => ({ items: [] })),
      removeWebhookDeadLetter: vi.fn(async () => ({ items: [] })),
    }
    const gw = nessaCloudWebhooksGateway(async () => ({ cloud: api }) as never)
    await gw.list()
    await gw.create({
      label: "Alerts",
      provider: NessaCloudHookProvider.Github,
      conversationId: CONVERSATION_ID,
    })
    await gw.revoke("whk_abc12")
    await gw.quota()
    await gw.deadLetters()
    await gw.dismissDeadLetter("dl_1")

    expect(api.listWebhooks).toHaveBeenCalledOnce()
    expect(api.createWebhook).toHaveBeenCalledWith({
      label: "Alerts",
      provider: NessaCloudHookProvider.Github,
      conversationId: CONVERSATION_ID,
    })
    expect(api.revokeWebhook).toHaveBeenCalledWith({ hookId: "whk_abc12" })
    expect(api.getWebhookQuota).toHaveBeenCalledOnce()
    expect(api.listWebhookDeadLetters).toHaveBeenCalledOnce()
    expect(api.removeWebhookDeadLetter).toHaveBeenCalledWith({ id: "dl_1" })
  })
})

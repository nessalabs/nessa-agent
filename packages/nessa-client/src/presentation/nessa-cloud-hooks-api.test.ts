import { describe, expect, it, vi } from "vitest"
import { NessaRpcError } from "../application/rpc-error.js"
import {
  createNessaCloudHooksApi,
  NessaCloudHooksError,
} from "./nessa-cloud-hooks-api.js"

const CONVERSATION_ID = "11111111-1111-4111-8111-111111111111"

const SAMPLE_HOOK = {
  hookId: "whk_abc123def456",
  label: "GitHub PRs",
  provider: "github" as const,
  conversationId: CONVERSATION_ID,
  url: "https://eu1.hooks.nessalabs.ai/hooks/whk_abc123def456",
  createdAt: 1_750_000_000,
  deliveredCount: 3,
}

describe("Nessa Cloud webhooks API", () => {
  it("dispatches list, create, revoke, quota, deadLetters, and dismissDeadLetter", async () => {
    const request = vi.fn(async (method: string) => {
      switch (method) {
        case "nessaCloudHooks.create":
          return {
            hook: SAMPLE_HOOK,
            signingSecret: "a".repeat(64),
            signatureHeader: "x-hub-signature-256",
          }
        case "nessaCloudHooks.quota":
          return {
            tier: "free",
            dailyIngestUsed: 12,
            dailyIngestLimit: 250,
            dailyEgressUsedBytes: 4096,
            dailyEgressLimitBytes: 10_485_760,
            queuedEvents: 0,
            queuedEventsLimit: 100,
            queuedBytes: 0,
            queuedBytesLimit: 5_242_880,
          }
        case "nessaCloudHooks.deadLetters":
        case "nessaCloudHooks.dismissDeadLetter":
          return {
            items: [
              {
                id: "dl_1",
                hookId: SAMPLE_HOOK.hookId,
                hookLabel: SAMPLE_HOOK.label,
                provider: "github",
                seq: 4,
                receivedAt: 1_750_000_100,
                reason: "invalid_signature",
              },
            ],
          }
        default:
          return {
            state: "connected",
            streamState: "live",
            hooks: [SAMPLE_HOOK],
          }
      }
    })
    const api = createNessaCloudHooksApi({ request })
    await api.list()
    const created = await api.create({
      label: "GitHub PRs",
      provider: "github",
      conversationId: CONVERSATION_ID,
    })
    expect(created.signingSecret).toHaveLength(64)
    await api.revoke({ hookId: SAMPLE_HOOK.hookId })
    await api.quota()
    await api.deadLetters()
    await api.dismissDeadLetter({ id: "dl_1" })

    expect(request.mock.calls).toEqual([
      ["nessaCloudHooks.list", {}],
      [
        "nessaCloudHooks.create",
        {
          label: "GitHub PRs",
          provider: "github",
          conversationId: CONVERSATION_ID,
        },
      ],
      ["nessaCloudHooks.revoke", { hookId: SAMPLE_HOOK.hookId }],
      ["nessaCloudHooks.quota", {}],
      ["nessaCloudHooks.deadLetters", {}],
      ["nessaCloudHooks.dismissDeadLetter", { id: "dl_1" }],
    ])
  })

  it("rejects contradictory list states or non-http(s) webhook URLs", async () => {
    for (const invalid of [
      { state: "disconnected", streamState: "idle", hooks: [SAMPLE_HOOK] },
      { state: "locked", streamState: "live", hooks: [] },
      {
        state: "connected",
        streamState: "live",
        hooks: [{ ...SAMPLE_HOOK, url: "javascript:alert(1)" }],
      },
    ]) {
      const api = createNessaCloudHooksApi({ request: async () => invalid })
      await expect(api.list()).rejects.toThrow()
    }
  })

  it("redacts untrusted RPC error details behind NessaCloudHooksError", async () => {
    const api = createNessaCloudHooksApi({
      request: async () => {
        throw new NessaRpcError("nessa_cloud_quota_exceeded", "secret-detail", {
          signingSecret: "sensitive-secret",
        })
      },
    })
    const caught = await api
      .create({
        label: "Hook",
        provider: "custom",
        conversationId: CONVERSATION_ID,
      })
      .catch((err: unknown) => err)
    expect(caught).toBeInstanceOf(NessaCloudHooksError)
    expect(String(caught)).not.toContain("sensitive")
    expect(String(caught)).not.toContain("secret-detail")
    expect(caught).toMatchObject({ refusal: "nessa_cloud_quota_exceeded" })
  })
})

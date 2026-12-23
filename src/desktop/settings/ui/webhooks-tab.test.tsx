// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import {
  NessaCloudDeadLetterReason,
  NessaCloudHookProvider,
  NessaCloudHooksError,
  NessaCloudHooksStreamState,
  NessaCloudTier,
  NessaRpcError,
  type NessaCloudHookCreateResult,
  type NessaCloudHookSummary,
  type NessaCloudStatus,
} from "@nessa/client"
import { ClipboardProvider } from "../../../conversation"
import type { NessaCloudGateway } from "../adapters/nessa-cloud-gateway"
import type { NessaCloudWebhooksGateway } from "../adapters/nessa-cloud-webhooks-gateway"
import { NessaCloudProvider, NessaCloudWebhooksProvider } from "./settings-wiring"
import { WebhooksTab } from "./webhooks-tab"
import { WebhookCreateDialog } from "./webhook-create-dialog"

const CONVERSATION_ID = "11111111-1111-4111-8111-111111111111"

let root: Root
let host: HTMLDivElement

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
})

const cloudDisconnected: NessaCloudGateway = {
  pollMs: 2000,
  read: async () => ({ state: "disconnected" }),
  signIn: async (provider) => ({
    state: "disconnected",
    signIn: {
      state: "waiting",
      url: `https://cloud.nessalabs.ai/desktop/enroll?state=test&provider=${provider ?? "google"}`,
      ...(provider ? { provider } : {}),
    },
  }),
  cancelSignIn: async () => ({ state: "disconnected" }),
  disconnect: async () => ({ state: "disconnected" }),
  open: () => {},
}

describe("WebhooksTab", () => {
  it("offers Nessa Cloud sign-in dialog when disconnected", async () => {
    const webhooksGateway: NessaCloudWebhooksGateway = {
      list: async () => ({
        state: "disconnected",
        streamState: NessaCloudHooksStreamState.Idle,
        hooks: [],
      }),
      create: vi.fn(),
      revoke: vi.fn(),
      quota: vi.fn(),
      deadLetters: vi.fn(async () => ({ items: [] })),
      dismissDeadLetter: vi.fn(async () => ({ items: [] })),
    }

    await act(async () =>
      root.render(
        <ClipboardProvider write={async () => {}}>
          <NessaCloudProvider gateway={cloudDisconnected}>
            <NessaCloudWebhooksProvider gateway={webhooksGateway}>
              <WebhooksTab />
            </NessaCloudWebhooksProvider>
          </NessaCloudProvider>
        </ClipboardProvider>,
      ),
    )

    expect(host.textContent).toContain("Nessa Cloud sign-in required")
    await act(async () => {
      document.querySelector<HTMLButtonElement>('[data-webhooks="sign-in"]')?.click()
    })
    expect(document.querySelector('[data-nessa-cloud="dialog"]')).not.toBeNull()
  })

  it("[NCHOOK-003|test|webhooks-settings-tab-creates-and-revokes-hook] creates a webhook, copies its one-time signing secret and URL, dismisses a dead-letter entry, and revokes the webhook", async () => {
    const copied: string[] = []
    let hooks: NessaCloudHookSummary[] = []
    let deadLetters = [
      {
        id: "dl_9",
        hookId: "whk_existing",
        hookLabel: "Old hook",
        provider: NessaCloudHookProvider.Github,
        seq: 9,
        receivedAt: 1_750_000_000,
        reason: NessaCloudDeadLetterReason.InvalidSignature,
      },
    ]

    const webhooksGateway: NessaCloudWebhooksGateway = {
      list: vi.fn(async () => ({
        state: "connected" as const,
        streamState:
          hooks.length > 0
            ? NessaCloudHooksStreamState.Live
            : NessaCloudHooksStreamState.Idle,
        hooks,
      })),
      create: vi.fn(async (params) => {
        const summary: NessaCloudHookSummary = {
          hookId: "whk_created_1",
          label: params.label,
          provider: params.provider,
          conversationId: params.conversationId,
          url: "https://eu1.hooks.nessalabs.ai/hooks/whk_created_1",
          createdAt: 1_750_000_100,
          deliveredCount: 0,
        }
        hooks = [summary]
        return {
          hook: summary,
          signingSecret: "f".repeat(64),
          signatureHeader: "x-hub-signature-256",
        }
      }),
      revoke: vi.fn(async (hookId) => {
        hooks = hooks.filter((h) => h.hookId !== hookId)
        return {
          state: "connected" as const,
          streamState: NessaCloudHooksStreamState.Idle,
          hooks,
        }
      }),
      quota: vi.fn(async () => ({
        tier: NessaCloudTier.Free,
        dailyIngestUsed: 3,
        dailyIngestLimit: 1000,
        dailyEgressUsedBytes: 512,
        dailyEgressLimitBytes: 52_428_800,
        queuedEvents: 0,
        queuedEventsLimit: 250,
        queuedBytes: 0,
        queuedBytesLimit: 10_485_760,
      })),
      deadLetters: vi.fn(async () => ({ items: deadLetters })),
      dismissDeadLetter: vi.fn(async (id) => {
        deadLetters = deadLetters.filter((item) => item.id !== id)
        return { items: deadLetters }
      }),
    }

    await act(async () =>
      root.render(
        <ClipboardProvider
          write={async (text) => {
            copied.push(text)
          }}
        >
          <NessaCloudProvider gateway={cloudDisconnected}>
            <NessaCloudWebhooksProvider gateway={webhooksGateway}>
              <WebhooksTab />
            </NessaCloudWebhooksProvider>
          </NessaCloudProvider>
        </ClipboardProvider>,
      ),
    )

    expect(host.textContent).toContain("Free plan · 3 / 1,000 events today")
    expect(host.textContent).toContain("Old hook · #9")

    await act(async () => {
      document.querySelector<HTMLButtonElement>('[data-webhooks="dismiss-dl_9"]')?.click()
    })
    expect(host.textContent).not.toContain("Old hook · #9")

    await act(async () => {
      document.querySelector<HTMLButtonElement>('[data-webhooks="open-create"]')?.click()
    })

    const labelInput = document.querySelector<HTMLInputElement>(
      '[data-webhooks="label-input"]',
    )
    const convInput = document.querySelector<HTMLInputElement>(
      '[data-webhooks="conversation-input"]',
    )
    if (!labelInput || !convInput) {
      throw new Error("expected webhook create inputs")
    }

    const setNativeValue = (el: HTMLInputElement, val: string) => {
      const setter = Object.getOwnPropertyDescriptor(
        window.HTMLInputElement.prototype,
        "value",
      )?.set
      setter?.call(el, val)
      el.dispatchEvent(new Event("input", { bubbles: true }))
    }

    await act(async () => {
      setNativeValue(labelInput, "Repo alerts")
      setNativeValue(convInput, CONVERSATION_ID)
    })

    await act(async () => {
      document
        .querySelector<HTMLButtonElement>('[data-webhooks="submit-create"]')
        ?.click()
    })

    expect(document.querySelector('[data-webhooks="created-secret"]')?.textContent).toBe(
      "f".repeat(64),
    )

    await act(async () => {
      document
        .querySelector<HTMLButtonElement>('[data-webhooks="copy-created-secret"]')
        ?.click()
    })
    await act(async () => {
      document
        .querySelector<HTMLButtonElement>('[data-webhooks="copy-created-url"]')
        ?.click()
    })
    expect(copied).toEqual([
      "f".repeat(64),
      "https://eu1.hooks.nessalabs.ai/hooks/whk_created_1",
    ])

    await act(async () => {
      document.querySelector<HTMLButtonElement>('[data-webhooks="done"]')?.click()
    })

    expect(host.textContent).toContain("Repo alerts")

    await act(async () => new Promise((resolve) => setTimeout(resolve, 0)))
    const more = document.querySelector<HTMLButtonElement>(
      '[data-webhooks="more-whk_created_1"]',
    )
    await act(async () => more?.focus())
    await act(async () => {
      more?.dispatchEvent(
        new MouseEvent("pointerdown", { bubbles: true, cancelable: true, button: 0 }),
      )
    })
    await act(async () => {
      document
        .querySelector<HTMLElement>('[data-webhooks="revoke-whk_created_1"]')
        ?.click()
    })
    expect(document.querySelector('[data-webhooks="revoke-dialog"]')).not.toBeNull()
    expect(host.textContent).toContain("Repo alerts")
    await act(async () => {
      document
        .querySelector<HTMLButtonElement>('[data-webhooks="confirm-revoke"]')
        ?.click()
    })
    expect(host.textContent).not.toContain("Repo alerts")
  })

  it("[DEVRUN-008|test|webhook-refused] shows typed refusal copy and no code inside create dialog on quota refusal", async () => {
    const webhooksGateway: NessaCloudWebhooksGateway = {
      list: async () => ({
        state: "connected",
        streamState: NessaCloudHooksStreamState.Idle,
        hooks: [],
      }),
      create: async () => {
        throw new NessaCloudHooksError(
          new NessaRpcError(
            "nessa_cloud_quota_exceeded",
            "limit",
            undefined,
            "7K2MQ4RT9XWB",
          ),
        )
      },
      revoke: vi.fn(),
      quota: async () => ({
        tier: NessaCloudTier.Free,
        dailyIngestUsed: 0,
        dailyIngestLimit: 1000,
        dailyEgressUsedBytes: 0,
        dailyEgressLimitBytes: 52_428_800,
        queuedEvents: 0,
        queuedEventsLimit: 250,
        queuedBytes: 0,
        queuedBytesLimit: 10_485_760,
      }),
      deadLetters: async () => ({ items: [] }),
      dismissDeadLetter: vi.fn(),
    }

    await act(async () =>
      root.render(
        <ClipboardProvider write={async () => {}}>
          <NessaCloudProvider gateway={cloudDisconnected}>
            <NessaCloudWebhooksProvider gateway={webhooksGateway}>
              <WebhooksTab />
            </NessaCloudWebhooksProvider>
          </NessaCloudProvider>
        </ClipboardProvider>,
      ),
    )

    await act(async () => {
      document.querySelector<HTMLButtonElement>('[data-webhooks="open-create"]')?.click()
    })

    const labelInput = document.querySelector<HTMLInputElement>(
      '[data-webhooks="label-input"]',
    )
    const convInput = document.querySelector<HTMLInputElement>(
      '[data-webhooks="conversation-input"]',
    )
    if (!labelInput || !convInput) {
      throw new Error("expected webhook create inputs")
    }
    const setter = Object.getOwnPropertyDescriptor(
      window.HTMLInputElement.prototype,
      "value",
    )?.set
    await act(async () => {
      setter?.call(labelInput, "Quota test")
      labelInput.dispatchEvent(new Event("input", { bubbles: true }))
      setter?.call(convInput, CONVERSATION_ID)
      convInput.dispatchEvent(new Event("input", { bubbles: true }))
    })
    await act(async () => {
      document
        .querySelector<HTMLButtonElement>('[data-webhooks="submit-create"]')
        ?.click()
    })

    expect(
      document.querySelector('[data-webhooks="dialog-error"]')?.textContent,
    ).toContain("plan tier")
    expect(document.querySelector(".cloud-error-code")).toBeNull()
  })

  it("[DEVRUN-008|test|webhooks-read-again] takes an unread list's error and code away once the list is read", async () => {
    let connect = (_: NessaCloudStatus) => {}
    const cloud: NessaCloudGateway = {
      ...cloudDisconnected,
      read: () => new Promise((resolve) => (connect = resolve)),
    }
    const list = vi
      .fn<NessaCloudWebhooksGateway["list"]>()
      .mockRejectedValueOnce(
        new NessaCloudHooksError(
          new NessaRpcError("internal_error", "No.", undefined, "7K2MQ4RT9XWB"),
        ),
      )
      .mockResolvedValue({
        state: "connected",
        streamState: NessaCloudHooksStreamState.Live,
        hooks: [],
      })
    const webhooksGateway: NessaCloudWebhooksGateway = {
      list,
      create: vi.fn(),
      revoke: vi.fn(),
      quota: () => Promise.reject(new Error("No.")),
      deadLetters: async () => ({ items: [] }),
      dismissDeadLetter: vi.fn(),
    }
    await act(async () =>
      root.render(
        <NessaCloudProvider gateway={cloud}>
          <NessaCloudWebhooksProvider gateway={webhooksGateway}>
            <WebhooksTab />
          </NessaCloudWebhooksProvider>
        </NessaCloudProvider>,
      ),
    )
    expect(host.textContent).toContain("could not be read")
    expect(host.querySelector(".cloud-error-code code")?.textContent).toBe(
      "7K2M-Q4RT-9XWB",
    )
    await act(async () =>
      connect({
        state: "connected",
        account: { userId: "u1", tier: "free", expiresAt: 1_800_000_000 },
      }),
    )
    expect(list).toHaveBeenCalledTimes(2)
    expect(host.textContent).not.toContain("could not be read")
    expect(host.querySelector(".cloud-error-code")).toBeNull()
  })

  it("preserves in-progress create dialog fields when conversations update", async () => {
    const onCreate = vi.fn(async () => {})
    const firstList = [{ id: CONVERSATION_ID, title: "First chat" }]
    const secondList = [
      { id: CONVERSATION_ID, title: "First chat (active)" },
      { id: "22222222-2222-4222-8222-222222222222", title: "Second chat" },
    ]

    await act(async () =>
      root.render(
        <WebhookCreateDialog
          open
          conversations={firstList}
          busy={false}
          error={{ text: "" }}
          created={undefined}
          onOpenChange={() => {}}
          onCreate={onCreate}
          onCopy={async () => {}}
        />,
      ),
    )

    const labelInput = document.querySelector<HTMLInputElement>(
      '[data-webhooks="label-input"]',
    )
    if (!labelInput) throw new Error("expected label input")
    const setter = Object.getOwnPropertyDescriptor(
      window.HTMLInputElement.prototype,
      "value",
    )?.set
    await act(async () => {
      setter?.call(labelInput, "Keep my typed name")
      labelInput.dispatchEvent(new Event("input", { bubbles: true }))
    })

    await act(async () =>
      root.render(
        <WebhookCreateDialog
          open
          conversations={secondList}
          busy={false}
          error={{ text: "" }}
          created={undefined}
          onOpenChange={() => {}}
          onCreate={onCreate}
          onCopy={async () => {}}
        />,
      ),
    )

    expect(
      document.querySelector<HTMLInputElement>('[data-webhooks="label-input"]')?.value,
    ).toBe("Keep my typed name")
  })

  it("fences stale create continuation across A -> B -> A gateway switch and ignores clipboard rejection", async () => {
    let resolveCreate:
      | ((val: {
          hook: NessaCloudHookSummary
          signingSecret: string
          signatureHeader: string
        }) => void)
      | null = null

    const makeGateway = (hooks: NessaCloudHookSummary[]): NessaCloudWebhooksGateway => ({
      list: vi.fn(async () => ({
        state: "connected" as const,
        streamState: NessaCloudHooksStreamState.Idle,
        hooks,
      })),
      create: vi.fn(
        () =>
          new Promise<NessaCloudHookCreateResult>((resolve) => {
            resolveCreate = resolve
          }),
      ),
      revoke: vi.fn(),
      quota: vi.fn(async () => ({
        tier: NessaCloudTier.Free,
        dailyIngestUsed: 0,
        dailyIngestLimit: 1000,
        dailyEgressUsedBytes: 0,
        dailyEgressLimitBytes: 52_428_800,
        queuedEvents: 0,
        queuedEventsLimit: 250,
        queuedBytes: 0,
        queuedBytesLimit: 10_485_760,
      })),
      deadLetters: vi.fn(async () => ({ items: [] })),
      dismissDeadLetter: vi.fn(),
    })

    const gatewayA = makeGateway([])
    const gatewayB = makeGateway([])

    const renderWith = (gw: NessaCloudWebhooksGateway) =>
      root.render(
        <ClipboardProvider
          write={async () => {
            throw new Error("clipboard denied")
          }}
        >
          <NessaCloudProvider gateway={cloudDisconnected}>
            <NessaCloudWebhooksProvider gateway={gw}>
              <WebhooksTab />
            </NessaCloudWebhooksProvider>
          </NessaCloudProvider>
        </ClipboardProvider>,
      )

    await act(async () => renderWith(gatewayA))
    await act(async () => {
      document.querySelector<HTMLButtonElement>('[data-webhooks="open-create"]')?.click()
    })

    const labelInput = document.querySelector<HTMLInputElement>(
      '[data-webhooks="label-input"]',
    )
    const convInput = document.querySelector<HTMLInputElement>(
      '[data-webhooks="conversation-input"]',
    )
    if (!labelInput || !convInput) throw new Error("expected inputs")
    const setter = Object.getOwnPropertyDescriptor(
      window.HTMLInputElement.prototype,
      "value",
    )?.set
    await act(async () => {
      setter?.call(labelInput, "Stale hook")
      labelInput.dispatchEvent(new Event("input", { bubbles: true }))
      setter?.call(convInput, CONVERSATION_ID)
      convInput.dispatchEvent(new Event("input", { bubbles: true }))
    })
    await act(async () => {
      document
        .querySelector<HTMLButtonElement>('[data-webhooks="submit-create"]')
        ?.click()
    })

    await act(async () => renderWith(gatewayB))
    await act(async () => renderWith(gatewayA))

    await act(async () => {
      resolveCreate?.({
        hook: {
          hookId: "whk_stale",
          label: "Stale hook",
          provider: NessaCloudHookProvider.Github,
          conversationId: CONVERSATION_ID,
          url: "https://eu1.hooks.nessalabs.ai/hooks/whk_stale",
          createdAt: 1_750_000_000,
          deliveredCount: 0,
        },
        signingSecret: "a".repeat(64),
        signatureHeader: "x-hub-signature-256",
      })
    })

    expect(host.textContent).not.toContain("Stale hook")
    expect(document.querySelector('[data-webhooks="created-secret"]')).toBeNull()
  })

  it("[DEVRUN-008|test|webhook-outage] closes revoke confirmation dialog and surfaces refusal text and its code when revoke fails", async () => {
    const existing: NessaCloudHookSummary = {
      hookId: "whk_fail_revoke",
      label: "Fail revoke hook",
      provider: NessaCloudHookProvider.Github,
      conversationId: CONVERSATION_ID,
      url: "https://eu1.hooks.nessalabs.ai/hooks/whk_fail_revoke",
      createdAt: 1_750_000_000,
      deliveredCount: 1,
    }
    const webhooksGateway: NessaCloudWebhooksGateway = {
      list: async () => ({
        state: "connected",
        streamState: NessaCloudHooksStreamState.Live,
        hooks: [existing],
      }),
      create: vi.fn(),
      revoke: async () => {
        throw new NessaCloudHooksError(
          new NessaRpcError(
            "nessa_cloud_upstream_unavailable",
            "down",
            undefined,
            "7K2MQ4RT9XWB",
          ),
        )
      },
      quota: async () => ({
        tier: NessaCloudTier.Free,
        dailyIngestUsed: 0,
        dailyIngestLimit: 1000,
        dailyEgressUsedBytes: 0,
        dailyEgressLimitBytes: 52_428_800,
        queuedEvents: 0,
        queuedEventsLimit: 250,
        queuedBytes: 0,
        queuedBytesLimit: 10_485_760,
      }),
      deadLetters: async () => ({ items: [] }),
      dismissDeadLetter: vi.fn(),
    }

    await act(async () =>
      root.render(
        <ClipboardProvider write={async () => {}}>
          <NessaCloudProvider gateway={cloudDisconnected}>
            <NessaCloudWebhooksProvider gateway={webhooksGateway}>
              <WebhooksTab />
            </NessaCloudWebhooksProvider>
          </NessaCloudProvider>
        </ClipboardProvider>,
      ),
    )

    const more = document.querySelector<HTMLButtonElement>(
      '[data-webhooks="more-whk_fail_revoke"]',
    )
    await act(async () => more?.focus())
    await act(async () => {
      more?.dispatchEvent(
        new MouseEvent("pointerdown", { bubbles: true, cancelable: true, button: 0 }),
      )
    })
    await act(async () => {
      document
        .querySelector<HTMLElement>('[data-webhooks="revoke-whk_fail_revoke"]')
        ?.click()
    })
    expect(document.querySelector('[data-webhooks="revoke-dialog"]')).not.toBeNull()
    await act(async () => {
      document
        .querySelector<HTMLButtonElement>('[data-webhooks="confirm-revoke"]')
        ?.click()
    })
    expect(document.querySelector('[data-webhooks="revoke-dialog"]')).toBeNull()
    expect(host.textContent).toContain("webhook service could not be reached")
    expect(host.querySelector(".cloud-error-code code")?.textContent).toBe(
      "7K2M-Q4RT-9XWB",
    )
  })
})

// @vitest-environment jsdom
import { configureStore } from "@reduxjs/toolkit"
import { act } from "react"
import { Provider } from "react-redux"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import {
  NessaCloudDeadLetterReason,
  NessaCloudHookProvider,
  NessaCloudHooksStreamState,
  Refusal,
  type WebhooksCreateResult,
  type NessaCloudHookSummary,
  type NessaCloudStatus,
} from "@nessa/client/internal"
import { ClipboardProvider } from "../../../conversation"
import type { NessaCloudGateway } from "../adapters/nessa-cloud-gateway"
import type { NessaCloudWebhooksGateway } from "../adapters/nessa-cloud-webhooks-gateway"
import { NessaCloudProvider, NessaCloudWebhooksProvider } from "./settings-wiring"
import { WebhooksTab } from "./webhooks-tab"
import { WebhookCreateDialog } from "./webhook-create-dialog"

const CONVERSATION_ID = "11111111-1111-4111-8111-111111111111"

const oneChat = configureStore({
  reducer: () => ({
    workspace: { sessions: { [CONVERSATION_ID]: { title: "Reconnect storm" } } },
  }),
})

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
  signIn: async () => ({
    state: "disconnected",
    signIn: {
      state: "waiting",
      url: "https://cloud.nessalabs.ai/device?state=test",
    },
  }),
  cancelSignIn: async () => ({ state: "disconnected" }),
  disconnect: async () => ({ state: "disconnected" }),
  open: () => {},
}

function losesFocusLikeABrowser() {
  const other = document.createElement("button")
  document.body.append(other)
  other.focus()
  other.remove()
}

describe("WebhooksTab", () => {
  it("offers Nessa Cloud sign-in dialog when disconnected", async () => {
    const webhooksGateway: NessaCloudWebhooksGateway = {
      list: async () => ({
        state: "disconnected",
        streamState: NessaCloudHooksStreamState.Idle,
        items: [],
      }),
      create: vi.fn(),
      setSigningSecret: vi.fn(),
      revoke: vi.fn(),
      deadLetters: vi.fn(async () => ({ items: [] })),
      dismissDeadLetter: vi.fn(async () => ({ items: [] })),
    }

    await act(async () =>
      root.render(
        <Provider store={oneChat}>
          <ClipboardProvider write={async () => {}}>
            <NessaCloudProvider gateway={cloudDisconnected}>
              <NessaCloudWebhooksProvider gateway={webhooksGateway}>
                <WebhooksTab />
              </NessaCloudWebhooksProvider>
            </NessaCloudProvider>
          </ClipboardProvider>
        </Provider>,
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
        deadLetterId: "dl_8",
        hookId: "hook_existing",
        hookLabel: "Old hook",
        provider: NessaCloudHookProvider.Github,
        count: 1,
        atSeconds: 1_750_000_000,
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
        items: hooks,
      })),
      create: vi.fn(async (params) => {
        const summary: NessaCloudHookSummary = {
          hookId: "hook_created_1",
          label: params.label,
          provider: params.provider,
          sessionId: params.conversationId,
          url: "https://nessalabs.ai/_api/v1/webhooks/in/preview-address",
          createdAtSeconds: 1_750_000_100,
          deliveredCount: 0,
          needsSigningSecret: false,
        }
        hooks = [summary]
        return {
          hook: summary,
          signingSecret: "f".repeat(64),
          signatureHeader: "x-hub-signature-256",
        }
      }),
      setSigningSecret: vi.fn(),
      revoke: vi.fn(async (hookId) => {
        hooks = hooks.filter((h) => h.hookId !== hookId)
        return {
          state: "connected" as const,
          streamState: NessaCloudHooksStreamState.Idle,
          items: hooks,
        }
      }),
      deadLetters: vi.fn(async () => ({ items: deadLetters })),
      dismissDeadLetter: vi.fn(async (id) => {
        if (id === "dl_8") {
          deadLetters = deadLetters.map((item) => ({ ...item, deadLetterId: "dl_9" }))
          throw new Error("no such line")
        }
        deadLetters = deadLetters.filter((item) => item.deadLetterId !== id)
        return { items: deadLetters }
      }),
    }

    await act(async () =>
      root.render(
        <Provider store={oneChat}>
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
          </ClipboardProvider>
        </Provider>,
      ),
    )

    expect(host.textContent).toContain("Old hook")

    await act(async () => {
      document.querySelector<HTMLButtonElement>('[data-webhooks="dismiss-dl_8"]')?.click()
    })
    expect(host.textContent).toContain("Could not dismiss it.")
    await act(async () => {
      document.querySelector<HTMLButtonElement>('[data-webhooks="dismiss-dl_9"]')?.click()
    })
    expect(host.textContent).not.toContain("Old hook")

    await act(async () => {
      document.querySelector<HTMLButtonElement>('[data-webhooks="open-create"]')?.click()
    })

    const labelInput = document.querySelector<HTMLInputElement>(
      '[data-webhooks="label-input"]',
    )
    if (!labelInput) {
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
      "https://nessalabs.ai/_api/v1/webhooks/in/preview-address",
    ])

    await act(async () => {
      document.querySelector<HTMLButtonElement>('[data-webhooks="done"]')?.click()
    })

    expect(host.textContent).toContain("Repo alerts")

    await act(async () => new Promise((resolve) => setTimeout(resolve, 0)))
    const more = document.querySelector<HTMLButtonElement>(
      '[data-webhooks="more-hook_created_1"]',
    )
    await act(async () => more?.focus())
    await act(async () => {
      more?.dispatchEvent(
        new MouseEvent("pointerdown", { bubbles: true, cancelable: true, button: 0 }),
      )
    })
    await act(async () => {
      document
        .querySelector<HTMLElement>('[data-webhooks="revoke-hook_created_1"]')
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

  it("[NCHOOK-003|test|the-github-app-is-one-row] connects the GitHub App once, then shows it once with its settings in the menu", async () => {
    let hooks: NessaCloudHookSummary[] = []
    let streamState: NessaCloudHooksStreamState = NessaCloudHooksStreamState.Idle
    let isDown = true
    let answer = () => {}
    const asked = new Promise<void>((resolve) => (answer = resolve))
    const opened: string[] = []
    const webhooksGateway: NessaCloudWebhooksGateway = {
      list: async () => {
        await asked
        return { state: "connected", streamState, items: hooks }
      },
      create: async (params) => {
        losesFocusLikeABrowser()
        if (isDown) throw new Error("down")
        const hook: NessaCloudHookSummary = {
          ...params,
          hookId: "hook_app",
          url: "https://nessalabs.ai/_api/v1/webhooks/in/preview-address",
          createdAtSeconds: 1_750_000_000,
          deliveredCount: 0,
          needsSigningSecret: false,
        }
        hooks = [hook]
        streamState = NessaCloudHooksStreamState.Connecting
        return { hook, signatureHeader: "x-nessa-signature" }
      },
      setSigningSecret: vi.fn(),
      revoke: vi.fn(),
      deadLetters: async () => ({ items: [] }),
      dismissDeadLetter: vi.fn(),
    }
    const cloud = { ...cloudDisconnected, open: (url: string) => void opened.push(url) }
    await act(async () =>
      root.render(
        <Provider store={oneChat}>
          <NessaCloudProvider gateway={cloud}>
            <NessaCloudWebhooksProvider gateway={webhooksGateway}>
              <WebhooksTab />
            </NessaCloudWebhooksProvider>
          </NessaCloudProvider>
        </Provider>,
      ),
    )
    expect(host.textContent).not.toContain("GitHub App")
    await act(async () => answer())
    expect(host.textContent).not.toContain("Idle")

    const connect = async () => {
      const button = host.querySelector<HTMLButtonElement>(
        '[data-webhooks="connect-github"]',
      )
      button?.focus()
      await act(async () => button?.click())
    }
    await connect()
    expect(host.textContent).toContain("Could not start GitHub App connection.")
    await vi.waitFor(() =>
      expect(document.activeElement?.getAttribute("data-webhooks")).toBe(
        "connect-github",
      ),
    )
    isDown = false
    await connect()

    expect(host.textContent?.split("GitHub App")).toHaveLength(2)
    expect(host.textContent).toContain("To Reconnect storm · 0 delivered")
    expect(host.textContent).not.toContain("Connecting")
    await vi.waitFor(() =>
      expect(document.activeElement?.getAttribute("data-webhooks")).toBe("more-hook_app"),
    )

    await act(async () => {
      host
        .querySelector('[data-webhooks="more-hook_app"]')
        ?.dispatchEvent(
          new MouseEvent("pointerdown", { bubbles: true, cancelable: true, button: 0 }),
        )
    })
    await act(async () =>
      document
        .querySelector<HTMLElement>('[data-webhooks="configure-hook_app"]')
        ?.click(),
    )
    expect(opened).toHaveLength(2)
    expect(opened[1]).toBe(opened[0])
  })

  it("[DEVRUN-008|test|webhook-refused] shows typed refusal copy and no code inside create dialog when webhooks are paused", async () => {
    const webhooksGateway: NessaCloudWebhooksGateway = {
      list: async () => ({
        state: "connected",
        streamState: NessaCloudHooksStreamState.Idle,
        items: [],
      }),
      create: async () => {
        throw new Refusal("nessaCloud.hooks", "webhooks_paused", "no", {
          message: "limit",
          listed: true,
          runId: "7K2MQ4RT9XWB",
        })
      },
      setSigningSecret: vi.fn(),
      revoke: vi.fn(),
      deadLetters: async () => ({ items: [] }),
      dismissDeadLetter: vi.fn(),
    }

    await act(async () =>
      root.render(
        <Provider store={oneChat}>
          <ClipboardProvider write={async () => {}}>
            <NessaCloudProvider gateway={cloudDisconnected}>
              <NessaCloudWebhooksProvider gateway={webhooksGateway}>
                <WebhooksTab />
              </NessaCloudWebhooksProvider>
            </NessaCloudProvider>
          </ClipboardProvider>
        </Provider>,
      ),
    )

    await act(async () => {
      document.querySelector<HTMLButtonElement>('[data-webhooks="open-create"]')?.click()
    })

    const labelInput = document.querySelector<HTMLInputElement>(
      '[data-webhooks="label-input"]',
    )
    if (!labelInput) {
      throw new Error("expected webhook create inputs")
    }
    const setter = Object.getOwnPropertyDescriptor(
      window.HTMLInputElement.prototype,
      "value",
    )?.set
    await act(async () => {
      setter?.call(labelInput, "Quota test")
      labelInput.dispatchEvent(new Event("input", { bubbles: true }))
    })
    await act(async () => {
      document
        .querySelector<HTMLButtonElement>('[data-webhooks="submit-create"]')
        ?.click()
    })

    expect(
      document.querySelector('[data-webhooks="dialog-error"]')?.textContent,
    ).toContain("isn’t making new webhooks")
    expect(document.querySelector(".cloud-error-code")).toBeNull()
  })

  it("keeps the keyboard on the page once a line is gone, and reads an unread list again when asked", async () => {
    const line = {
      deadLetterId: "dl_1",
      hookId: "hook_gone",
      count: 1,
      atSeconds: 1_750_000_000,
      reason: NessaCloudDeadLetterReason.InvalidSignature,
    }
    const list = vi
      .fn<NessaCloudWebhooksGateway["list"]>()
      .mockRejectedValueOnce(new Error("away"))
      .mockResolvedValue({
        state: "connected",
        streamState: NessaCloudHooksStreamState.Live,
        items: [],
      })
    const webhooksGateway: NessaCloudWebhooksGateway = {
      list,
      create: vi.fn(),
      setSigningSecret: vi.fn(),
      revoke: vi.fn(),
      deadLetters: async () => ({ items: [line] }),
      dismissDeadLetter: async () => ({ items: [] }),
    }
    await act(async () =>
      root.render(
        <NessaCloudProvider gateway={cloudDisconnected}>
          <NessaCloudWebhooksProvider gateway={webhooksGateway}>
            <WebhooksTab />
          </NessaCloudWebhooksProvider>
        </NessaCloudProvider>,
      ),
    )
    const press = async (name: string) => {
      const button = host.querySelector<HTMLButtonElement>(`[data-webhooks="${name}"]`)
      button?.focus()
      await act(async () => button?.click())
    }
    await press("read-again")
    expect(host.textContent).not.toContain("could not be read")
    await press("dismiss-dl_1")
    await vi.waitFor(() =>
      expect(document.activeElement?.getAttribute("data-webhooks")).toBe("open-create"),
    )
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
        new Refusal("nessaCloud.hooks", "internal_error", "no", {
          message: "No.",
          listed: true,
          runId: "7K2MQ4RT9XWB",
        }),
      )
      .mockResolvedValue({
        state: "connected",
        streamState: NessaCloudHooksStreamState.Live,
        items: [],
      })
    const webhooksGateway: NessaCloudWebhooksGateway = {
      list,
      create: vi.fn(),
      setSigningSecret: vi.fn(),
      revoke: vi.fn(),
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
        account: { account: "u1" },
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
          onSetSecret={async () => {}}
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
          onSetSecret={async () => {}}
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
        items: hooks,
      })),
      create: vi.fn(
        () =>
          new Promise<WebhooksCreateResult>((resolve) => {
            resolveCreate = resolve
          }),
      ),
      setSigningSecret: vi.fn(),
      revoke: vi.fn(),
      deadLetters: vi.fn(async () => ({ items: [] })),
      dismissDeadLetter: vi.fn(),
    })

    const gatewayA = makeGateway([])
    const gatewayB = makeGateway([])

    const renderWith = (gw: NessaCloudWebhooksGateway) =>
      root.render(
        <Provider store={oneChat}>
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
          </ClipboardProvider>
        </Provider>,
      )

    await act(async () => renderWith(gatewayA))
    await act(async () => {
      document.querySelector<HTMLButtonElement>('[data-webhooks="open-create"]')?.click()
    })

    const labelInput = document.querySelector<HTMLInputElement>(
      '[data-webhooks="label-input"]',
    )
    if (!labelInput) throw new Error("expected inputs")
    const setter = Object.getOwnPropertyDescriptor(
      window.HTMLInputElement.prototype,
      "value",
    )?.set
    await act(async () => {
      setter?.call(labelInput, "Stale hook")
      labelInput.dispatchEvent(new Event("input", { bubbles: true }))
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
          hookId: "hook_stale",
          label: "Stale hook",
          provider: NessaCloudHookProvider.Github,
          sessionId: CONVERSATION_ID,
          url: "https://nessalabs.ai/_api/v1/webhooks/in/preview-address",
          createdAtSeconds: 1_750_000_000,
          deliveredCount: 0,
          needsSigningSecret: false,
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
      hookId: "hook_fail_revoke",
      label: "Fail revoke hook",
      provider: NessaCloudHookProvider.Github,
      sessionId: CONVERSATION_ID,
      url: "https://nessalabs.ai/_api/v1/webhooks/in/preview-address",
      createdAtSeconds: 1_750_000_000,
      deliveredCount: 1,
      needsSigningSecret: false,
    }
    const webhooksGateway: NessaCloudWebhooksGateway = {
      list: async () => ({
        state: "connected",
        streamState: NessaCloudHooksStreamState.Live,
        items: [existing],
      }),
      create: vi.fn(),
      setSigningSecret: vi.fn(),
      revoke: async () => {
        throw new Refusal("nessaCloud.hooks", "cloud_unreachable", "no", {
          message: "down",
          listed: true,
          runId: "7K2MQ4RT9XWB",
        })
      },
      deadLetters: async () => ({ items: [] }),
      dismissDeadLetter: vi.fn(),
    }

    await act(async () =>
      root.render(
        <Provider store={oneChat}>
          <ClipboardProvider write={async () => {}}>
            <NessaCloudProvider gateway={cloudDisconnected}>
              <NessaCloudWebhooksProvider gateway={webhooksGateway}>
                <WebhooksTab />
              </NessaCloudWebhooksProvider>
            </NessaCloudProvider>
          </ClipboardProvider>
        </Provider>,
      ),
    )

    const more = document.querySelector<HTMLButtonElement>(
      '[data-webhooks="more-hook_fail_revoke"]',
    )
    await act(async () => more?.focus())
    await act(async () => {
      more?.dispatchEvent(
        new MouseEvent("pointerdown", { bubbles: true, cancelable: true, button: 0 }),
      )
    })
    await act(async () => {
      document
        .querySelector<HTMLElement>('[data-webhooks="revoke-hook_fail_revoke"]')
        ?.click()
    })
    expect(document.querySelector('[data-webhooks="revoke-dialog"]')).not.toBeNull()
    await act(async () => {
      document
        .querySelector<HTMLButtonElement>('[data-webhooks="confirm-revoke"]')
        ?.click()
    })
    expect(document.querySelector('[data-webhooks="revoke-dialog"]')).toBeNull()
    expect(host.textContent).toContain("Nessa Cloud could not be reached")
    expect(host.querySelector(".cloud-error-code code")?.textContent).toBe(
      "7K2M-Q4RT-9XWB",
    )
  })

  it("[NCHOOK-009|test|a-secret-is-pasted-after-the-address-exists] gives a Stripe webhook its secret after its address was made, or later from the list", async () => {
    let hook: NessaCloudHookSummary | undefined
    const listed = () => ({
      state: "connected" as const,
      streamState: NessaCloudHooksStreamState.Live,
      items: hook ? [hook] : [],
    })
    const given: string[] = []
    const webhooksGateway: NessaCloudWebhooksGateway = {
      list: async () => listed(),
      create: async (params) => {
        hook = {
          ...params,
          hookId: "hook_1",
          url: "https://nessalabs.ai/_api/v1/webhooks/in/preview-address",
          createdAtSeconds: 1_750_000_000,
          deliveredCount: 0,
          needsSigningSecret: true,
        }
        return { hook, signatureHeader: "stripe-signature" }
      },
      setSigningSecret: async (_, secret) => {
        given.push(secret)
        if (hook) hook = { ...hook, needsSigningSecret: false }
        return listed()
      },
      revoke: vi.fn(),
      deadLetters: async () => ({ items: [] }),
      dismissDeadLetter: vi.fn(),
    }
    await act(async () =>
      root.render(
        <Provider store={oneChat}>
          <NessaCloudProvider gateway={cloudDisconnected}>
            <NessaCloudWebhooksProvider gateway={webhooksGateway}>
              <WebhooksTab />
            </NessaCloudWebhooksProvider>
          </NessaCloudProvider>
        </Provider>,
      ),
    )
    const at = <Kind extends HTMLElement>(name: string) => {
      const found = document.querySelector<Kind>(`[data-webhooks="${name}"]`)
      if (!found) throw new Error(`expected ${name}`)
      return found
    }
    const press = (name: string) => act(async () => at(name).click())
    const type = (name: string, text: string) =>
      act(async () => {
        const input = at<HTMLInputElement>(name)
        const prototype = window.HTMLInputElement.prototype
        Object.getOwnPropertyDescriptor(prototype, "value")?.set?.call(input, text)
        input.dispatchEvent(new Event("input", { bubbles: true }))
      })
    const opens = async (name: string) => {
      const trigger = at(name)
      const pressed = { bubbles: true, cancelable: true, button: 0 }
      await act(async () => new Promise((resolve) => setTimeout(resolve, 0)))
      await act(async () => trigger.focus())
      await act(async () => {
        trigger.dispatchEvent(new MouseEvent("pointerdown", pressed))
      })
    }

    await press("open-create")
    await type("label-input", "Payments")
    await opens("provider-choice")
    await act(async () =>
      document
        .querySelector<HTMLElement>('[role="menuitemradio"][data-value="stripe"]')
        ?.click(),
    )
    await press("submit-create")
    expect(document.querySelector('[data-webhooks="created-secret"]')).toBeNull()
    expect(at<HTMLButtonElement>("save-secret").disabled).toBe(true)
    await press("secret-later")
    expect(host.textContent).toContain("needs its signing secret")

    await opens("more-hook_1")
    await press("secret-hook_1")
    await vi.waitFor(async () => {
      await act(async () => new Promise((resolve) => setTimeout(resolve, 0)))
      at("secret-input")
    })
    await type("secret-input", " whsec_12345678 ")
    await press("save-secret")
    expect(given).toEqual(["whsec_12345678"])
    expect(document.querySelector('[data-webhooks="create-dialog"]')).toBeNull()
    expect(host.textContent).toContain("0 delivered")
  })
})

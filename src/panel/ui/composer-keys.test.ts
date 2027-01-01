// @vitest-environment jsdom
import * as React from "react"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"

import {
  bindConversation,
  openConversation,
  readStarted,
  scenarioEffects,
  setActive,
  setDraft,
  viewReceived,
  type ConversationView,
} from "../../conversation/testing"
import { makeStore, type AppStore } from "../../store"
import { sessionReady } from "../../session/adapters/store/slice"
import { setSelection } from "../../conversation/adapters/store/slice"
import { createAttachmentResources } from "../adapters/attachment-resources"
import { App } from "./app"
import { ClockProvider } from "../../clock"
import type { ConversationChoices } from "../adapters/agent-choices"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

let host: HTMLDivElement
let root: Root
let store: AppStore
let attachmentResources: ReturnType<typeof createAttachmentResources>
let animateDescriptor: PropertyDescriptor | undefined

function view(
  conversationId: string,
  queued: number,
  revision: string,
): ConversationView {
  return {
    questions: [],
    sessionId: conversationId,
    artifacts: [],
    notes: [],
    unreadable: [],
    unreadableTruncated: false,
    agent: "claude",
    model: "claude-sonnet-5",
    approvalMode: "ask",
    approvalModes: [
      { id: "ask", name: "Provider asks", description: "Provider asks where required." },
    ],
    title: null,
    revision,
    queueComplete: true,
    transcriptState: "complete",
    truncated: false,
    messages: [],
    pending: Array.from({ length: queued }, (_, index) => ({
      turnId: `${conversationId}:queued:${index}`,
      text: `Waiting ${index + 1}`,
      attachments: [],
      files: [],
      mode: "queued" as const,
    })),
    reviewsWaiting: [],
    questionsWaiting: [],
    permissions: [],
    tools: [],
    capabilities: {
      queue: true,
      steer: false,
      resume: false,
      permissions: false,
      imageInput: false,
      agentFeatures: {
        permissionDenial: "unknown",
        nativeHookSuppression: "unknown",
        nativeHooks: "off",
        compactionReporting: "unsupported_not_implemented",
        modelSwitchReporting: "unsupported_not_implemented",
        permissionDeferral: "unsupported_not_implemented",
        elicitationForwarding: "unknown",
        preToolPolicy: "unsupported_not_implemented",
        policyEndTurn: "unsupported",
        policyCloseSession: "unsupported",
        incomingElicitation: "unsupported",
      },
    },
    lifecycle: { phase: "attached" },
  }
}

function queue(conversationId: string, count: number, revision: string) {
  const requestId = `${conversationId}:read`
  store.dispatch(bindConversation({ id: conversationId, serverId: conversationId }))
  store.dispatch(readStarted({ id: conversationId, requestId }))
  store.dispatch(
    viewReceived({
      id: conversationId,
      requestId,
      serverId: conversationId,
      view: view(conversationId, count, revision),
    }),
  )
}

function panel(choices?: ConversationChoices) {
  return React.createElement(
    React.StrictMode,
    null,
    React.createElement(Provider, {
      store,
      children: React.createElement(ClockProvider, {
        now: () => 1_000,
        elapsed: () => 1_000,
        children: React.createElement(App, {
          attachmentResources,
          canChoosePaths: false,
          digest: async () => "digest",
          openPillStorage: () => window.localStorage,
          followConversationChoices: (show) => {
            show({
              catalog: choices?.catalog ?? {
                items: [],
                defaultAgent: "claude",
                nativeHooks: { claude: "off", codex: "off" },
                catalog: { revision: 1, source: "baseline", overrideState: "none" },
                snapshotId: 1,
                gatewayEpoch: "0123456789abcdef0123456789abcdef",
                launchSources: [],
                runtimes: [],
              },
              chosenAgent: choices?.chosenAgent,
            })
            return () => undefined
          },
        }),
      }),
    }),
  )
}

it("shows the catalog model beside the voice control on a new draft", async () => {
  store.dispatch(
    sessionReady({ hello: {}, health: {} } as Parameters<typeof sessionReady>[0]),
  )
  const choices: ConversationChoices = {
    chosenAgent: "claude",
    catalog: {
      defaultAgent: "claude",
      nativeHooks: { claude: "off", codex: "off" },
      catalog: { revision: 1, source: "baseline", overrideState: "none" },
      snapshotId: 1,
      gatewayEpoch: "0123456789abcdef0123456789abcdef",
      launchSources: [],
      runtimes: [],
      items: [
        {
          agent: "claude",
          launchSource: "default",
          defaultModel: "claude-sonnet-5",
          models: [
            {
              modelId: "claude-sonnet-5",
              displayName: "Sonnet 5",
              maxContextWindowTokens: 1_000_000,
              reasoning: true,
              imageInput: true,
              effortLevels: [],
              startLevels: [],
              fastMode: false,
              approvalModes: [
                {
                  id: "ask",
                  name: "Provider asks",
                  description: "Claude asks where required.",
                },
              ],
            },
          ],
        },
      ],
    },
  }
  await act(async () => root.render(panel(choices)))
  const picker = host.querySelector<HTMLButtonElement>(
    '[data-slot="model-picker-trigger"]',
  )
  expect(picker?.getAttribute("aria-label")).toBe("Model: Sonnet 5")
  expect(store.getState().conversation.conversations[0]?.selection).toEqual({
    agent: "claude",
    model: "claude-sonnet-5",
    approvalMode: "ask",
  })
  expect(picker?.classList.contains("nessa-composer-model")).toBe(true)
  expect(picker?.parentElement?.nextElementSibling?.getAttribute("aria-label")).toBe(
    "Start voice input",
  )

  act(() => {
    store.dispatch(
      setSelection({
        id: "c0",
        selection: {
          agent: "claude",
          model: "claude-retired-4",
          approvalMode: "ask",
        },
      }),
    )
    store.dispatch(bindConversation({ id: "c0", serverId: "saved" }))
  })
  await act(async () => root.render(panel(choices)))
  expect(
    host
      .querySelector<HTMLButtonElement>('[data-slot="model-picker-trigger"]')
      ?.getAttribute("aria-label"),
  ).toBe("Model: claude-retired-4")
})

it("binds the displayed catalog fallback when the host choice is stale", async () => {
  store.dispatch(
    sessionReady({ hello: {}, health: {} } as Parameters<typeof sessionReady>[0]),
  )
  const choices: ConversationChoices = {
    chosenAgent: "removed-agent",
    catalog: {
      defaultAgent: "codex",
      nativeHooks: { claude: "off", codex: "off" },
      catalog: { revision: 1, source: "baseline", overrideState: "none" },
      snapshotId: 1,
      gatewayEpoch: "0123456789abcdef0123456789abcdef",
      launchSources: [],
      runtimes: [],
      items: [
        {
          agent: "codex",
          launchSource: "default",
          defaultModel: "astra",
          models: [
            {
              modelId: "astra",
              displayName: "Astra",
              maxContextWindowTokens: 100_000,
              reasoning: true,
              imageInput: false,
              effortLevels: [],
              startLevels: [],
              fastMode: false,
              approvalModes: [
                { id: "ask", name: "Ask", description: "Ask before changes." },
              ],
            },
          ],
        },
      ],
    },
  }
  await act(async () => root.render(panel(choices)))
  expect(
    host
      .querySelector<HTMLButtonElement>('[data-slot="model-picker-trigger"]')
      ?.getAttribute("aria-label"),
  ).toBe("Model: Astra")
  expect(store.getState().conversation.conversations[0]?.selection).toEqual({
    agent: "codex",
    model: "astra",
    approvalMode: "ask",
  })
})

function chips() {
  return host.querySelectorAll('[data-pill="queue"]')
}

beforeEach(() => {
  vi.stubGlobal("matchMedia", (query: string) => ({
    matches: false,
    media: query,
    addEventListener: () => {},
    removeEventListener: () => {},
  }))
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    },
  )
  animateDescriptor = Object.getOwnPropertyDescriptor(Element.prototype, "animate")
  Object.defineProperty(Element.prototype, "animate", {
    configurable: true,
    value: vi.fn(() => ({ cancel: vi.fn() })),
  })
  Object.assign(Range.prototype, {
    getBoundingClientRect: () => new DOMRect(),
    getClientRects: () => [new DOMRect()],
  })
  attachmentResources = createAttachmentResources()
  store = makeStore({
    attachments: attachmentResources,
    canChoosePaths: false,
    conversation: scenarioEffects("echo"),
  })
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
  if (animateDescriptor)
    Object.defineProperty(Element.prototype, "animate", animateDescriptor)
  else delete (Element.prototype as { animate?: unknown }).animate
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
})

it("keeps one queue chip in its conversation across repeated renders and tab switches", async () => {
  queue("c0", 2, "r1")

  for (let render = 0; render < 8; render += 1) {
    await act(async () => root.render(panel()))
  }
  expect(chips()).toHaveLength(1)
  expect(chips()[0]?.textContent).toBe("Queued2 messages")

  await act(async () => queue("c0", 3, "r2"))
  expect(chips()).toHaveLength(1)
  expect(chips()[0]?.textContent).toBe("Queued3 messages")

  await act(async () => queue("c0", 0, "r3"))
  expect(chips()).toHaveLength(0)

  await act(async () => queue("c0", 2, "r4"))
  expect(chips()).toHaveLength(1)
  expect(chips()[0]?.textContent).toBe("Queued2 messages")

  await act(async () => {
    store.dispatch(openConversation())
  })
  expect(chips()).toHaveLength(0)

  await act(async () => {
    store.dispatch(setActive("c0"))
  })
  expect(chips()).toHaveLength(1)
  expect(chips()[0]?.textContent).toBe("Queued2 messages")
}, 20_000)

it("[PANELSEND-001|test|no-switch-in-the-panel] offers no choice of delivery while an answer runs", async () => {
  queue("c0", 0, "r1")
  const running = view("c0", 0, "r2")
  store.dispatch(readStarted({ id: "c0", requestId: "running" }))
  store.dispatch(
    viewReceived({
      id: "c0",
      requestId: "running",
      serverId: "c0",
      view: {
        ...running,
        capabilities: { ...running.capabilities, steer: true },
        messages: [
          {
            turnId: "turn",
            status: "running",
            userText: "go",
            parts: [],
            attachments: [],
            files: [],
          } as unknown as ConversationView["messages"][number],
        ],
      },
    }),
  )
  await act(async () => root.render(panel()))
  expect(host.querySelector('[aria-label="Stop active and queued work"]')).not.toBeNull()
  expect(host.querySelector('[aria-label="Message delivery mode"]')).toBeNull()
})

it("[PANELSEND-002|test|a-held-key-sends-once] Command+Return sends to a tab behind, once", async () => {
  store.dispatch(
    sessionReady({ hello: {}, health: {} } as Parameters<typeof sessionReady>[0]),
  )
  store.dispatch(setDraft({ draft: [{ type: "text", text: "later" }] }))
  await act(async () => root.render(panel()))
  const press = (repeat: boolean) =>
    act(async () => {
      host.querySelector('[data-slot="chat-composer-editor"]')?.dispatchEvent(
        new KeyboardEvent("keydown", {
          key: "Enter",
          metaKey: true,
          repeat,
          bubbles: true,
          cancelable: true,
        }),
      )
    })
  await press(false)
  await press(true)
  const { activeId, conversations } = store.getState().conversation
  expect(activeId).toBe("c0")
  expect(conversations).toHaveLength(2)
  expect(conversations[0]?.draft).toEqual([])
  expect(conversations[1]?.turns[0]).toMatchObject({
    content: [{ type: "text", text: "later" }],
  })
})

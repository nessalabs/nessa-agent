// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import {
  changeModel,
  followWorkspace,
  loadWorkspace,
  sendMessage,
} from "../adapters/store/commands"
import { astra, fakeSource, opus, settle, testStore } from "../testing"
import {
  AgentSetupProvider,
  type AgentSetupSource,
} from "../../../onboarding/ui/selected-agent-setup"
import { WorkspaceSendRecovery } from "./send-failure"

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

function setup(): AgentSetupSource {
  return {
    readiness: {
      read: vi.fn(async () => ({
        ok: true as const,
        agents: { claude: "needs-authentication" as const, codex: "ready" as const },
      })),
    },
    installations: {
      subscribe: () => () => {},
      offers: vi.fn(async () => []),
      install: vi.fn(),
    },
    signIn: vi.fn(async () => {}),
    loginAvailable: vi.fn(async () => true),
  }
}

async function refusedOnClaude() {
  const source = fakeSource()
  const store = testStore(source)
  await store.dispatch(loadWorkspace())
  store.dispatch(followWorkspace())
  await settle()
  const sessionId = "a"
  expect(store.getState().workspace.sessions.a?.model).toEqual(opus)
  source.refuse("send", "agent-not-configured")
  await store.dispatch(sendMessage({ sessionId, text: "Hey", initiator: "person" }))
  await settle()
  await act(async () =>
    root.render(
      <Provider store={store}>
        <AgentSetupProvider source={setup()}>
          <WorkspaceSendRecovery sessionId={sessionId} />
        </AgentSetupProvider>
      </Provider>,
    ),
  )
  return { store, sessionId }
}

const card = (name: string) => host.querySelector(`[aria-label="${name} setup"]`)

it("[KIROSI-005|test|same-agent] shows the refused agent's setup while the chat stays on it", async () => {
  await refusedOnClaude()
  await vi.waitFor(() => expect(card("Claude")).not.toBeNull())
})

it("[KIROSI-005|test|switched-ready] removes the card when the chat moves to a ready agent", async () => {
  const { store, sessionId } = await refusedOnClaude()
  await vi.waitFor(() => expect(card("Claude")).not.toBeNull())
  await act(async () => {
    store.dispatch(changeModel({ sessionId, model: astra }))
    await settle()
  })
  await vi.waitFor(() => expect(host.querySelector("section")).toBeNull())
})

it("[KIROSI-005|test|switched-back] brings the card back when the chat returns to the refused agent", async () => {
  const { store, sessionId } = await refusedOnClaude()
  await act(async () => {
    store.dispatch(changeModel({ sessionId, model: astra }))
    await settle()
  })
  await vi.waitFor(() => expect(host.querySelector("section")).toBeNull())
  await act(async () => {
    store.dispatch(changeModel({ sessionId, model: opus }))
    await settle()
  })
  await vi.waitFor(() => expect(card("Claude")).not.toBeNull())
})

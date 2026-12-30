// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import type { AgentView } from "../../../../conversation"
import keyAsk from "../../../../../crates/nessa-session-view/tests/key-ask.json"
import { sampleSecretsGateway, SecretsProvider } from "../../../secrets"
import {
  followWorkspace,
  loadWorkspace,
  openSession,
} from "../../adapters/store/commands"
import { emptyTranscript, type TranscriptLease } from "../../model/transcript"
import { fakeSource, settle, testStore } from "../../testing"
import { AgentViews } from "./agent-views"

const ask = keyAsk as AgentView
const KEY = `sk_test_${"M4deUp0nly7Key".repeat(3)}`

let root: Root
let host: HTMLElement

beforeEach(() => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  host = document.body.appendChild(document.createElement("div"))
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  document.body.replaceChildren()
  vi.unstubAllGlobals()
})

async function shown(lease?: TranscriptLease) {
  const source = fakeSource()
  const store = testStore(source)
  await store.dispatch(loadWorkspace())
  store.dispatch(followWorkspace())
  await settle()
  await store.dispatch(openSession({ sessionId: "a" }))
  let revision = 100
  const put = (view: AgentView) =>
    act(async () => {
      source.emit({
        kind: "transcript",
        transcript: {
          ...emptyTranscript("a"),
          revision: ++revision,
          ...(lease ? { lease } : {}),
          messages: [{ id: "m1", at: 1, role: "agent", parts: [], views: [view] }],
        },
      })
      await settle()
    })
  await put(ask)
  const gateway = sampleSecretsGateway()
  let keepNow = () => {}
  const kept = new Promise<void>((resolve) => (keepNow = resolve))
  const keep = gateway.keep
  const send = vi.spyOn(source, "send")
  await act(async () =>
    root.render(
      <Provider store={store}>
        <SecretsProvider
          value={{
            ...gateway,
            keep: async (...given) => {
              await kept
              return keep(...given)
            },
          }}
        >
          <AgentViews sessionId="a" views={[ask]} />
          <AgentViews sessionId="a" views={[ask]} />
        </SecretsProvider>
      </Provider>,
    ),
  )
  const give = async () => {
    await vi.waitFor(() => expect(host.querySelector("input")).not.toBeNull())
    await act(async () => {
      const field = host.querySelector("input")
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(
        field,
        KEY,
      )
      field?.dispatchEvent(new Event("input", { bubbles: true }))
    })
    await press("Use in this chat", 0)
  }
  const finish = () =>
    act(async () => {
      keepNow()
      await settle()
    })
  return { put, send, give, finish }
}

const press = (words: string, at: number) =>
  act(async () => {
    const all = [...host.querySelectorAll("button")]
    all.filter(({ textContent }) => textContent === words)[at]?.click()
    await settle()
  })

it("[CHATSECRET-001|test|the-ids-agree] answers with the gateway's own button", async () => {
  const { send, give, finish } = await shown()
  await give()
  expect(send).not.toHaveBeenCalled()
  await finish()
  expect(send).toHaveBeenCalledOnce()
  expect(send.mock.lastCall?.[0]).toMatchObject({
    text: ask.actions?.[0]?.answer,
    press: { viewId: ask.viewId, version: "1.0", action: "ready" },
  })
})

it("[CHATSECRET-003|test|changed-meanwhile] sends nothing when the agent ended the ask while the key was kept", async () => {
  const { put, send, give, finish } = await shown()
  await give()
  await put({ ...ask, state: "ended" })
  await finish()
  expect(send).not.toHaveBeenCalled()
})

it("[CHATSECRET-003|test|two-cards] sends one answer when both cards of an ask are used", async () => {
  const { send, give, finish } = await shown()
  await give()
  await press("Not now", 1)
  await finish()
  expect(send).toHaveBeenCalledOnce()
  expect(send.mock.lastCall?.[0]).toMatchObject({ press: { action: "not_now" } })
})

it("[CHATSECRET-007|test|in-a-sandbox] has no field in a chat that works on another machine", async () => {
  await shown({ state: "live", environment: "org_sandbox" })
  expect(host.textContent).toContain("STRIPE_SECRET_KEY")
  expect(host.querySelector("input, button")).toBeNull()
})

const draft: AgentView = {
  viewId: "11111111-1111-4111-8111-111111111111",
  version: "1.0",
  state: "open",
  kind: "message",
  message: { to: "Mia", text: "Running late." },
  actions: [{ id: "send", label: "Send", answer: "Send it." }],
  fallback: "A message to Mia is ready.",
}

it("lets sent words go once the chat holds their message after a lost answer (CHATVIEW-018)", async () => {
  const source = fakeSource()
  const store = testStore(source)
  await store.dispatch(loadWorkspace())
  store.dispatch(followWorkspace())
  await settle()
  await store.dispatch(openSession({ sessionId: "a" }))
  const send = vi.spyOn(source, "send")
  source.refuse("send", "unavailable")
  const show = (view: AgentView) =>
    act(async () => {
      root.render(
        <Provider store={store}>
          <AgentViews sessionId="a" views={[view]} />
        </Provider>,
      )
      await settle()
    })
  const field = () => host.querySelector("textarea")
  await show(draft)
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value")?.set?.call(
      field(),
      "Late, sorry.",
    )
    field()?.dispatchEvent(new Event("input", { bubbles: true }))
  })
  await press("Send", 0)
  expect(send.mock.lastCall?.[0]).toMatchObject({ press: { words: "Late, sorry." } })
  const rewritten = {
    ...draft,
    version: "3.0",
    message: { to: "Mia", text: "Ten minutes!" },
  }
  await show(rewritten)
  expect(field()?.value).toBe("Late, sorry.")
  await act(async () => {
    source.emit({
      kind: "transcript",
      transcript: {
        ...emptyTranscript("a"),
        revision: 100,
        messages: [
          { id: `${send.mock.lastCall?.[0].messageId}`, at: 1, role: "user", parts: [] },
        ],
      },
    })
    await settle()
  })
  expect(field()?.value).toBe("Ten minutes!")
})

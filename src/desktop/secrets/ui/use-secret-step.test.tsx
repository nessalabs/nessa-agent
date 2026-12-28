// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import { expect, it, vi } from "vitest"
import { setComposerText } from "../../workspace/adapters/store/commands"
import { outboxOf, ready } from "../../workspace/testing"
import { ReplyPill } from "../../workspace/ui/overview/reply-pill"
import { sampleSecretsGateway } from "../adapters/sample-secrets"
import { SecretsProvider } from "./secrets-context"

vi.mock("./secret-step-parts", () => {
  throw new Error("gone")
})

it("[NAMEDSECRET-003|test|the-check-does-not-load] says the message was not sent, above it", async () => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  const { store } = await ready()
  const [sessionId] = Object.keys(store.getState().workspace.sessions)
  store.dispatch(setComposerText({ sessionId, text: "hello" }))
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  await act(async () =>
    root.render(
      <Provider store={store}>
        <SecretsProvider value={sampleSecretsGateway()}>
          <ReplyPill sessionId={sessionId} agent="Codex" onLeave={() => {}} />
        </SecretsProvider>
      </Provider>,
    ),
  )
  const before = outboxOf(store, sessionId).length
  expect(host.querySelector("[data-send-failure]")).toBeNull()
  await act(async () => {
    host
      .querySelector("textarea")
      ?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }))
  })
  expect(host.querySelector("[data-send-failure]")?.textContent).toContain("Not sent")
  expect(outboxOf(store, sessionId)).toHaveLength(before)
  expect(store.getState().workspace.composerText[sessionId]?.text).toBe("hello")
  await act(async () => root.unmount())
  host.remove()
})

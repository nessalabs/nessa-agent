// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import { expect, it, onTestFinished, vi } from "vitest"
import type { AgentView } from "../../../../conversation"
import { changeFeatures } from "../../../app-mode"
import { sampleTools } from "../../../tools/adapters/sample-tools"
import { toolChoices } from "../../../tools/application/tool-choices"
import { ToolsContext } from "../../../tools/ui/tools-context"
import { loadWorkspace, openSession, openView } from "../../adapters/store/commands"
import { fakeSource, settle, testStore } from "../../testing"
import { ToolsAskHere } from "./tools-ask"

const ask = { names: ["database" as const], why: "It has a database." }
const view: AgentView & { tools: typeof ask } = {
  viewId: "one",
  version: "1.0",
  state: "open",
  kind: "tools",
  tools: ask,
  fallback: "",
}
const services = {
  kind: "companion",
  sessionId: "a",
  companion: { appId: null, view: "services" },
} as const

async function pressed() {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  changeFeatures({ kind: "mode", mode: "advanced" })
  const host = document.body.appendChild(document.createElement("div"))
  const root = createRoot(host)
  onTestFinished(async () => {
    await act(async () => root.unmount())
    changeFeatures({ kind: "mode", mode: "simple" })
    document.body.replaceChildren()
    vi.unstubAllGlobals()
  })
  const store = testStore(fakeSource())
  await store.dispatch(loadWorkspace())
  await store.dispatch(openSession({ sessionId: "a" }))
  const project = store.getState().workspace.sessions["a"]?.channelId ?? ""
  const source = sampleTools({
    [project]: { viewId: "one", state: "open", tools: ["database"] },
  })
  let arrive = () => {}
  const arrived = new Promise<void>((resolve) => (arrive = resolve))
  const slow: typeof source = {
    ...source,
    answer: async (...given) => {
      const answered = await source.answer(...given)
      await arrived
      return answered
    },
  }
  await act(async () => {
    root.render(
      <Provider store={store}>
        <ToolsContext value={toolChoices(slow, () => () => {})}>
          <ToolsAskHere view={view} sessionId="a" disabled={false} />
        </ToolsContext>
      </Provider>,
    )
    await settle()
  })
  await act(async () => {
    const add = [...host.querySelectorAll("button")].find(
      ({ textContent }) => textContent === "Add 1",
    )
    expect(add).toBeDefined()
    add?.click()
    await settle()
  })
  const finish = () =>
    act(async () => {
      arrive()
      await settle()
    })
  const shown = () => store.getState().workspace.chatDetails.view
  return { store, host, finish, shown }
}

it("opens the page of the tool that was added", async () => {
  const { host, finish, shown } = await pressed()
  await finish()
  expect(host.textContent).toContain("Database added")
  expect(shown()).toMatchObject({ sessionId: "a", companion: { view: "database" } })
})

it("[PROJTOOLS-006|test|opens-only-where-it-was-pressed] leaves another chat or page as it is", async () => {
  const chat = await pressed()
  await act(async () => void chat.store.dispatch(openSession({ sessionId: "b" })))
  await chat.finish()
  expect(chat.host.textContent).toContain("Database added")
  expect(chat.shown()).toBeNull()
  const page = await pressed()
  await act(async () => void page.store.dispatch(openView(services)))
  await page.finish()
  expect(page.shown()).toMatchObject({ companion: { view: "services" } })
})

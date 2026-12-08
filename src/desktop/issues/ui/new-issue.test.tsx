// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, describe, expect, it } from "vitest"
import { ClockProvider } from "../../../clock"
import { loadWorkspace } from "../../workspace/adapters/store/commands"
import { fakeSource, settle, testIndex, testStore } from "../../workspace/testing"
import type { Channel } from "../../workspace/model/workspace-index"
import { inMemoryIssues } from "../adapters/in-memory/in-memory-issues"
import { IssuesProvider } from "./issues-context"
import { NewIssue } from "./issues-view"

let host: HTMLDivElement

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  class Observer {
    observe() {}
    unobserve() {}
    disconnect() {}
  }
  Object.assign(globalThis, { ResizeObserver: Observer, IntersectionObserver: Observer })
  host = document.createElement("div")
  document.body.append(host)
})

afterEach(() => host.remove())

const timers = { now: () => 1_700_000_000_000, after: () => () => undefined }
const terra = { provider: "openai", modelId: "gpt-5.6-terra" }
const sonnet = { provider: "anthropic", modelId: "claude-sonnet-5" }
const agents = [
  { agent: "claude", model: sonnet },
  { agent: "codex", model: terra },
]

const runsOn = (channel: Channel): Channel =>
  channel.id === "desktop"
    ? { ...channel, defaults: { model: terra, access: "ask" }, agents }
    : channel.id === "empty"
      ? { ...channel, defaults: { model: sonnet, access: "ask" }, agents }
      : channel

async function render() {
  const base = testIndex()
  const store = testStore(fakeSource({ ...base, channels: base.channels.map(runsOn) }))
  await store.dispatch(loadWorkspace())
  await settle()
  const gateway = inMemoryIssues()
  const asked: Parameters<typeof gateway.create>[0][] = []
  const create = gateway.create.bind(gateway)
  gateway.create = (params) => {
    asked.push(params)
    return create(params)
  }
  const root = createRoot(host)
  await act(async () =>
    root.render(
      <Provider store={store}>
        <ClockProvider now={() => 1000} elapsed={() => 1000}>
          <IssuesProvider
            source={{ gateway: (id) => (id === "local" ? gateway : undefined) }}
            timers={timers}
            newId={() => "id"}
          >
            <NewIssue project="desktop" onClose={() => undefined} />
          </IssuesProvider>
        </ClockProvider>
      </Provider>,
    ),
  )
  await act(async () => settle(20))
  return { root, asked }
}

function found<T>(value: T | null | undefined): T {
  if (value === null || value === undefined) throw new Error("not on the page")
  return value
}

const select = (label: string) =>
  found(document.querySelector<HTMLSelectElement>(`select[aria-label="${label}"]`))

const options = (label: string) =>
  [...select(label).options].map((option) => option.value)

function setValue(field: HTMLSelectElement | HTMLTextAreaElement, value: string) {
  const prototype = Object.getPrototypeOf(field) as object
  found(Object.getOwnPropertyDescriptor(prototype, "value")?.set).call(field, value)
}

async function choose(label: string, value: string) {
  await act(async () => {
    const field = select(label)
    setValue(field, value)
    field.dispatchEvent(new Event("change", { bubbles: true }))
  })
}

async function type(text: string) {
  await act(async () => {
    const field = found(document.querySelector<HTMLTextAreaElement>("textarea"))
    setValue(field, text)
    field.dispatchEvent(new Event("input", { bubbles: true }))
  })
}

async function submit() {
  await act(async () => {
    found(document.querySelector<HTMLFormElement>("form.issues-new-form")).requestSubmit()
    await settle(20)
  })
}

describe("New task", () => {
  it("AGENTSEL-011: hands it first to the agent its project starts on, and follows the project", async () => {
    const { root } = await render()
    expect(options("Hand to")).toEqual(["codex", "claude", ""])
    expect(select("Hand to").value).toBe("codex")
    await choose("Project", "empty")
    expect(options("Hand to")).toEqual(["claude", "codex", ""])
    expect(select("Hand to").value).toBe("claude")
    await act(async () => root.unmount())
  })

  it("keeps Nobody yet once picked, and opens the issue with no lead", async () => {
    const { root, asked } = await render()
    await choose("Hand to", "")
    expect(select("Hand to").value).toBe("")
    await type("Ship the export fix")
    await submit()
    expect(asked).toHaveLength(1)
    expect(asked[0]).not.toHaveProperty("startLead")
    await act(async () => root.unmount())
  })

  it("starts the lead on the project's agent and model when nobody changed it", async () => {
    const { root, asked } = await render()
    await type("Ship the export fix")
    await submit()
    expect(asked[0]?.startLead).toEqual({ agent: "codex", model: "gpt-5.6-terra" })
    await act(async () => root.unmount())
  })
})

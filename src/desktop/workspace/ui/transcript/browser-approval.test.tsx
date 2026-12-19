// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it } from "vitest"
import {
  followWorkspace,
  loadWorkspace,
  openSession,
} from "../../adapters/store/commands"
import { workspaceActions } from "../../adapters/store/slice"
import { emptyTranscript, type Approval, type StepPart } from "../../model/transcript"
import { fakeSource, settle, summary, testStore } from "../../testing"
import { BrowserFoldedLines, BrowserTabAsks } from "./browser-approval"

const sessionId = "b"

const actAsk: Approval = {
  id: "review-9",
  command: "browser_act",
  reason: "",
  origin: { kind: "app", server: "nessa-agents", tool: "browser_act" },
  options: [
    { id: "deny", label: "Deny", choice: "deny" },
    { id: "always", label: "Always allow using expenses.test", choice: "always" },
    { id: "once", label: "Allow once", choice: "once" },
  ],
  ask: "tool",
  browser: {
    tool: "browser_act",
    site: "expenses.test",
    sites: [],
    tabs: [],
    tab: "tab-1",
    steps: [{ kind: "click", element: 4, omitted: 0 }],
  },
}

let host: HTMLDivElement

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  host = document.createElement("div")
  document.body.append(host)
})

afterEach(() => host.remove())

async function storeWith(approvals: readonly Approval[]) {
  const source = fakeSource()
  const transcript = { ...emptyTranscript(sessionId), revision: 1, approvals }
  source.transcripts.set(sessionId, transcript)
  const store = testStore(source)
  await store.dispatch(loadWorkspace())
  store.dispatch(openSession({ sessionId }))
  store.dispatch(workspaceActions.transcriptLoaded({ transcript }))
  await settle()
  return { source, store }
}

it("[BROWSER-038|test|bar-answers-the-card] the bar on the agent's tab answers the card's review and leaves with it", async () => {
  const { source, store } = await storeWith([actAsk])
  const root = createRoot(host)
  await act(async () =>
    root.render(
      <Provider store={store}>
        <BrowserTabAsks tabId="tab-2" />
        <div data-tab="1">
          <BrowserTabAsks tabId="tab-1" />
        </div>
      </Provider>,
    ),
  )
  const bars = host.querySelectorAll(".workspace-browser-ask")
  expect(bars).toHaveLength(1)
  expect(bars[0]?.closest("[data-tab]")).not.toBeNull()
  expect(bars[0]?.textContent).toContain("expenses.test")
  expect(document.activeElement).toBe(document.body)
  const once = host.querySelector<HTMLButtonElement>(".workspace-approval-once")
  expect(once?.disabled).toBe(false)
  await act(async () => {
    once?.click()
    await settle(20)
  })
  expect(source.calls).toContainEqual([
    "approve",
    sessionId,
    "review-9",
    "once",
    "person",
    "once",
  ])
  await act(async () => {
    store.dispatch(
      workspaceActions.transcriptLoaded({
        transcript: { ...emptyTranscript(sessionId), revision: 2, approvals: [] },
      }),
    )
    await settle()
  })
  expect(host.querySelector(".workspace-browser-ask")).toBeNull()
  root.unmount()
})

it("[BROWSER-038|test|folded-from-result] folds an answered browser step to one line, and leaves other steps alone", async () => {
  const { store } = await storeWith([])
  const steps: StepPart[] = [
    { kind: "step", step: "run", label: "Run tests" },
    {
      kind: "step",
      step: "run",
      label: "browser_act",
      id: "t2",
      browser: { tool: "browser_act", answered: "allowed_always", site: "expenses.test" },
    },
    {
      kind: "step",
      step: "run",
      label: "browser_read",
      id: "t3",
      browser: { tool: "browser_read", answered: "denied", site: "wiki.test" },
    },
  ]
  const root = createRoot(host)
  await act(async () =>
    root.render(
      <Provider store={store}>
        <BrowserFoldedLines sessionId={sessionId} steps={steps} />
      </Provider>,
    ),
  )
  const lines = [...host.querySelectorAll(".workspace-approval-folded")].map(
    (line) => line.textContent,
  )
  expect(lines).toHaveLength(2)
  expect(lines[0]).toMatch(/to use expenses\.test from now on$/)
  expect(lines[1]).toMatch(/read wiki\.test$/)
  root.unmount()
})

it("[BROWSER-038|test|bar-answers-the-card] draws no bar for a chat someone shared with the person", async () => {
  const source = fakeSource()
  const store = testStore(source)
  store.dispatch(followWorkspace())
  await store.dispatch(loadWorkspace())
  await settle()
  await act(async () => {
    source.emit({
      kind: "session",
      session: {
        ...summary("g", "desktop", 500, "idle", { revision: 1 }),
        access: "use",
      },
    })
    await settle()
  })
  store.dispatch(
    workspaceActions.transcriptLoaded({
      transcript: { ...emptyTranscript("g"), revision: 1, approvals: [actAsk] },
    }),
  )
  const root = createRoot(host)
  await act(async () =>
    root.render(
      <Provider store={store}>
        <BrowserTabAsks tabId="tab-1" />
      </Provider>,
    ),
  )
  expect(host.querySelector(".workspace-browser-ask")).toBeNull()
  root.unmount()
})

it("[BROWSER-038|test|bar-answers-the-card] the bar answers while its chat is in no pane, and says why an answer failed", async () => {
  const source = fakeSource()
  const transcript = { ...emptyTranscript(sessionId), revision: 1, approvals: [actAsk] }
  source.transcripts.set(sessionId, transcript)
  const store = testStore(source)
  await store.dispatch(loadWorkspace())
  store.dispatch(workspaceActions.transcriptLoaded({ transcript }))
  await settle()
  source.refuse("approve", "unavailable")
  const root = createRoot(host)
  await act(async () =>
    root.render(
      <Provider store={store}>
        <BrowserTabAsks tabId="tab-1" />
      </Provider>,
    ),
  )
  await act(async () => {
    host.querySelector<HTMLButtonElement>(".workspace-approval-once")?.click()
    await settle(20)
  })
  expect(source.calls.filter((call) => call[0] === "approve")).toHaveLength(1)
  const failure = host.querySelector(".workspace-browser-ask-failure")
  expect(failure?.getAttribute("role")).toBe("status")
  expect(failure?.textContent).toBe("Nessa couldn’t confirm this just now.")
  expect(
    host.querySelector<HTMLButtonElement>(".workspace-approval-once")?.disabled,
  ).toBe(false)
  source.refuse("approve", undefined)
  await act(async () => {
    host.querySelector<HTMLButtonElement>(".workspace-approval-once")?.click()
    await settle(20)
  })
  expect(source.calls.filter((call) => call[0] === "approve")).toHaveLength(2)
  expect(host.querySelector(".workspace-browser-ask-failure")).toBeNull()
  await act(async () => root.unmount())
})

// @vitest-environment jsdom
import { readFileSync } from "node:fs"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it } from "vitest"
import { followWorkspace, loadWorkspace } from "../../adapters/store/commands"
import { emptyTranscript, type Transcript } from "../../model/transcript"
import type { OwnerAsk as Ask } from "../../model/workspace-index"
import {
  fakeSource,
  settle,
  summary,
  testIndex,
  testStore,
  type FakeSource,
} from "../../testing"
import { OwnerAsk } from "./owner-ask"
import { useRetryMessage } from "../decisions/decision-answers"
import { selectOutbox } from "../../adapters/store/selectors"
import { WorkspaceSourceError } from "../../application/ports"
import { AccessApprovalsProvider, createChatApprovals } from "../../../../conversation"

let root: Root
let host: HTMLDivElement

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  host = document.createElement("div")
  document.body.append(host)
  const raw = createRoot(host)
  const approvals = createChatApprovals()
  root = {
    render(node) {
      raw.render(
        <AccessApprovalsProvider approvals={approvals}>{node}</AccessApprovalsProvider>,
      )
    },
    unmount() {
      raw.unmount()
    },
  }
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
})

const ask: Ask = {
  askId: "fedcba9876543210fedcba9876543210",
  question: "Allow full access in this chat?",
  choices: [
    { label: "Approve", consequence: "Raises this chat to Full access." },
    { label: "Not now", consequence: "Keeps this chat's access as it is." },
  ],
  recommended: 1,
  reason: "The toolchain installs outside the project.",
  access: {
    mode: "full",
    grants: [
      "Agents in this chat can run any command",
      "They won't ask you before they act",
      "You can undo this from Access, under the message box",
    ],
  },
}

function sayConversation(
  source: FakeSource,
  working: boolean,
  access?: Transcript["access"],
): void {
  const held: Transcript = source.transcripts.get("c") ?? {
    ...emptyTranscript("c"),
    revision: 1,
  }
  const next: Transcript = {
    ...held,
    access: access ?? held.access ?? { mode: "ask", modes: ["ask", "auto", "full"] },
    activity: working ? { label: "Running the tests", since: 1 } : null,
    revision: held.revision + 1,
  }
  source.transcripts.set("c", next)
  act(() => source.emit({ kind: "transcript", transcript: next }))
}

const button = (name: string): HTMLButtonElement => {
  const found = [...host.querySelectorAll<HTMLButtonElement>("button")].find(
    (each) => each.textContent === name,
  )
  if (!found) throw new Error(`no button ${name}`)
  return found
}

it("sends Approve only once the session's conversation says it runs at the access", async () => {
  const index = testIndex()
  const source = fakeSource({
    ...index,
    sessions: index.sessions.map((session) =>
      session.id === "c" ? summary("c", "desktop", 100, "needs-you", { ask }) : session,
    ),
  })
  source.setAccess = (...args) => {
    source.calls.push(["setAccess", ...args])
    return Promise.resolve()
  }
  const store = testStore(source)
  await store.dispatch(loadWorkspace())
  store.dispatch(followWorkspace())
  sayConversation(source, false)
  await settle()
  await act(async () =>
    root.render(
      <Provider store={store}>
        <OwnerAsk sessionId="c" />
      </Provider>,
    ),
  )
  await act(async () => button("Approve").click())
  await act(async () => settle(10))
  const sends = () => source.calls.filter((call) => call[0] === "send")
  expect(source.calls.filter((call) => call[0] === "setAccess")).toHaveLength(1)
  expect(sends()).toEqual([])
  expect(host.querySelector("[aria-busy='true']")).not.toBeNull()
  sayConversation(source, false, {
    mode: "ask",
    modes: ["ask", "auto", "full"],
    changing: "full",
  })
  await act(async () => settle(10))
  expect(sends()).toEqual([])
  sayConversation(source, false, { mode: "full", modes: ["ask", "auto", "full"] })
  await act(async () => settle(10))
  expect(sends()).toHaveLength(1)
  expect(sends()[0]?.[1]).toMatchObject({ text: "Approve", expectedAskId: ask.askId })
})

it("sends no Approve when the ask leaves before the access arrives", async () => {
  const index = testIndex()
  const source = fakeSource({
    ...index,
    sessions: index.sessions.map((session) =>
      session.id === "c" ? summary("c", "desktop", 100, "needs-you", { ask }) : session,
    ),
  })
  source.setAccess = (...args) => {
    source.calls.push(["setAccess", ...args])
    return Promise.resolve()
  }
  const store = testStore(source)
  await store.dispatch(loadWorkspace())
  store.dispatch(followWorkspace())
  sayConversation(source, false)
  await settle()
  await act(async () =>
    root.render(
      <Provider store={store}>
        <OwnerAsk sessionId="c" />
      </Provider>,
    ),
  )
  await act(async () => button("Approve").click())
  await act(async () => settle(10))
  act(() =>
    source.emit({
      kind: "session",
      session: summary("c", "desktop", 110, "idle", { revision: 2 }),
    }),
  )
  await act(async () => settle(10))
  sayConversation(source, false, { mode: "full", modes: ["ask", "auto", "full"] })
  await act(async () => settle(10))
  expect(source.calls.filter((call) => call[0] === "send")).toEqual([])
})

it("[DHLP-002|test|screening-pill-is-not-a-button] draws a screening question as plain text: centered, with no pointer and no hover fill", async () => {
  const css = readFileSync("src/desktop/workspace/ui/transcript/owner-ask.css", "utf8")
  const style = document.createElement("style")
  style.textContent = css
  document.head.append(style)
  const index = testIndex()
  const source = fakeSource({
    ...index,
    sessions: index.sessions.map((session) =>
      session.id === "c"
        ? summary("c", "desktop", 100, "idle", {
            ask: { ...ask, access: undefined, screeningDeadlineMs: 90 },
          })
        : session,
    ),
  })
  const store = testStore(source)
  await store.dispatch(loadWorkspace())
  await act(async () =>
    root.render(
      <Provider store={store}>
        <OwnerAsk sessionId="c" />
      </Provider>,
    ),
  )
  const question = host.querySelector(".decision-chat-pill-question")
  if (!question) throw new Error("no question")
  expect(host.querySelector("button")).toBeNull()
  expect(host.querySelector('[role="status"]')?.textContent).toBe("Screening…")
  const drawn = getComputedStyle(question)
  expect(drawn.lineHeight).toBe(drawn.height)
  expect(drawn.cursor).not.toBe("pointer")
  expect(css).not.toMatch(/(^|[^n])\.decision-chat-pill-question:hover/)
  style.remove()
})

it("sends a refused access answer again while its question still waits", async () => {
  const index = testIndex()
  const source = fakeSource({
    ...index,
    sessions: index.sessions.map((session) =>
      session.id === "c" ? summary("c", "desktop", 100, "needs-you", { ask }) : session,
    ),
  })
  const sent: (string | undefined)[] = []
  source.send = async (message) => {
    sent.push(message.expectedAskId)
    throw new WorkspaceSourceError(
      "unavailable",
      undefined,
      { code: "agent_unavailable", message: "The agent is unavailable." },
      false,
    )
  }
  const store = testStore(source)
  await store.dispatch(loadWorkspace())
  store.dispatch(followWorkspace())
  sayConversation(source, false)
  await settle()
  let again: (messageId: string) => Promise<void> = async () => {}
  const Again = () => {
    again = useRetryMessage("c")
    return null
  }
  await act(async () =>
    root.render(
      <Provider store={store}>
        <OwnerAsk sessionId="c" />
        <Again />
      </Provider>,
    ),
  )
  await act(async () => button("Not now").click())
  await act(async () => settle(10))
  expect(sent).toEqual([ask.askId])
  const [row] = selectOutbox(store.getState(), "c")
  await act(async () => again(row?.id ?? ""))
  expect(sent).toEqual([ask.askId, ask.askId])
})

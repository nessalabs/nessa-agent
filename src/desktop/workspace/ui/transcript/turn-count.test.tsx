// @vitest-environment jsdom
import { act } from "react"
import type { Root } from "react-dom/client"
import { Provider } from "react-redux"
import { workspaceActions } from "../../adapters/store/slice"
import { afterEach, beforeEach, expect, it } from "vitest"
import type { ChangesSource } from "../../application/ports"
import type { ChangedTurn } from "../../model/changed-turns"
import { emptyTranscript, type Message as MessageValue } from "../../model/transcript"
import type { TranscriptView } from "../../model/transcript-view"
import { fakeSource, settle, testStore } from "../../testing"
import { loadWorkspace, openSession } from "../../adapters/store/commands"
import { ChangesProvider } from "../chrome/changes-source"
import { useTurnsReadOnOpen } from "../chrome/changed-turns-source"
import { clockedRoot } from "./testing/clocked-root"
import { Message } from "./message"

let root: Root
let host: HTMLDivElement

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  window.matchMedia ??= ((query: string) => ({
    matches: false,
    media: query,
    addEventListener() {},
    removeEventListener() {},
  })) as unknown as typeof window.matchMedia
  host = document.createElement("div")
  document.body.append(host)
  root = clockedRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
})

const reply = (id: string): MessageValue => ({
  id: `${id}/reply`,
  role: "agent",
  at: 1,
  turn: 1,
  parts: [
    { kind: "step", step: "run", label: "Run", id: `${id}-t`, status: "completed" },
    { kind: "text", text: "Done." },
  ],
})

const turn = (turnId: string, files: number): ChangedTurn => ({
  turnId,
  changed: { files, additions: 6, deletions: 0 },
  others: 0,
  isWhole: true,
})

const changes: ChangesSource = {
  glance: async () => ({ state: "notRepository" }),
  turns: async () => ({
    turns: [turn("one", 2), turn("two", 0), turn("three", 1)],
    isKeeping: false,
  }),
  read: async () => ({ state: "notRepository" }),
  file: async () => ({ state: "binary" }),
  guide: async () => null,
}

function Replies({ view }: { view: TranscriptView }) {
  useTurnsReadOnOpen("a")
  return ["one", "two", "three"].map((id) => (
    <Message
      key={id}
      sessionId="a"
      message={reply(id)}
      isNew={false}
      view={view}
      linkable
    />
  ))
}

async function counts(view: TranscriptView) {
  const store = testStore(fakeSource())
  await store.dispatch(loadWorkspace())
  store.dispatch(openSession({ sessionId: "a" }))
  store.dispatch(
    workspaceActions.transcriptLoaded({
      transcript: { ...emptyTranscript("a"), revision: 2, messages: [reply("three")] },
    }),
  )
  await act(async () => {
    root.render(
      <Provider store={store}>
        <ChangesProvider source={changes}>
          <Replies view={view} />
        </ChangesProvider>
      </Provider>,
    )
    await settle()
  })
  return { store, found: [...host.querySelectorAll<HTMLElement>("[data-turn-changed]")] }
}

it("[TURNCARD-002|test|beside-the-tools][TURNCARD-002|test|not-twice] counts an earlier turn beside its tools, and the latest only on the card", async () => {
  const { store, found } = await counts("detailed")
  expect(found.map((each) => each.dataset.turnChanged)).toEqual(["one"])
  expect(found[0]?.textContent).toContain("2 files")
  expect(found[0]?.closest(".workspace-turn-head")).not.toBeNull()
  await act(async () => found[0]?.click())
  expect(store.getState().workspace.chatDetails.view).toMatchObject({
    kind: "changes",
    turnId: "one",
  })
})

it("[TURNCARD-002|test|under-in-compact] counts it under the message in the compact view", async () => {
  const { found } = await counts("compact")
  expect(found.map((each) => each.dataset.turnChanged)).toEqual(["one"])
  expect(found[0]?.dataset.under).toBe("true")
})

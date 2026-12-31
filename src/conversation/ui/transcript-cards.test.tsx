// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { ClockProvider } from "../../clock"
import { textContent, type AgentPlan, type Conversation, type Turn } from "../model"
import { Transcript } from "./transcript"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

const store = {
  dispatch: vi.fn(),
  getState: () => ({}),
  subscribe: () => () => {},
  replaceReducer: vi.fn(),
}

let container: HTMLDivElement
let root: Root

beforeEach(() => {
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    },
  )
  Element.prototype.scrollTo ??= () => {}
  container = document.createElement("div")
  document.body.append(container)
  root = createRoot(container)
})

afterEach(() => {
  act(() => root.unmount())
  container.remove()
  vi.unstubAllGlobals()
})

const planOf = (turnId: string): AgentPlan => ({
  version: `${turnId}/1`,
  turnId,
  running: false,
  steps: [{ text: `Step of ${turnId}`, status: "pending" }],
})
const asked = (turnId: string): Turn => ({
  id: `${turnId}:user`,
  from: "user",
  turnId,
  receipt: "delivered",
  content: textContent(`Ask ${turnId}`),
})
const answered = (turnId: string, text: string, status = "completed"): Turn => ({
  id: `${turnId}:assistant`,
  from: "assistant",
  turnId,
  text,
  status,
  parts: [
    ...(text
      ? [{ offset: 0, kind: "text" as const, text, toolId: "", noticeId: "" }]
      : []),
    {
      offset: 1,
      kind: "tool" as const,
      text: "",
      toolId: `${turnId}-plan`,
      noticeId: "",
    },
  ],
  plan: planOf(turnId),
})
const planCall = (turnId: string) => ({
  turnId,
  toolId: `${turnId}-plan`,
  title: "Update plan",
  kind: "other",
  status: "completed",
  input: "{}",
  details: "",
  mcp: { server: "nessa-agents", tool: "update_plan" },
})

function draw(turns: Turn[], calls: string[]) {
  const conversation = {
    id: "chat",
    title: "Chat",
    phase: "idle",
    draft: [],
    turns,
    remote: {
      artifacts: [],
      notes: [],
      questions: [],
      questionsWaiting: [],
      reviewsWaiting: [],
      permissions: [],
      pending: [],
      tools: calls.map(planCall),
      lifecycle: { phase: "attached" },
      queueComplete: true,
      transcriptState: "complete",
      truncated: false,
    },
  } as unknown as Conversation
  act(() =>
    root.render(
      <Provider store={store as never}>
        <ClockProvider now={() => 0} elapsed={() => 0}>
          <Transcript
            conversation={conversation}
            ground="ink"
            animateMount={false}
            streamText={false}
            emptyState={false}
            statusLabel=""
            gatewayAvailable
            onOpenPaste={() => {}}
            onOpenQuote={() => {}}
          />
        </ClockProvider>
      </Provider>,
    ),
  )
}

const order = (...words: string[]) => {
  const text = container.textContent ?? ""
  const places = words.map((word) => text.indexOf(word))
  expect(places).not.toContain(-1)
  expect(places).toEqual([...places].sort((a, b) => a - b))
}

it("draws each plan under the answer that set it, and its call as no step (CHATVIEW-012)", () => {
  draw(
    [asked("one"), answered("one", "First."), asked("two"), answered("two", "Second.")],
    ["one", "two"],
  )
  order("First.", "Step of one", "Ask two", "Second.", "Step of two")
  expect(container.querySelectorAll("[data-plan]")).toHaveLength(2)
  expect(container.textContent).not.toMatch(/Ran \d/)
})

it("keeps the plan of a turn that has no line of its own in its place (CHATVIEW-012)", () => {
  draw([answered("own", "", "running")], ["own"])
  order("Step of own")
  draw(
    [
      asked("one"),
      answered("one", "First."),
      answered("own", "", "running"),
      asked("two"),
    ],
    ["one", "own"],
  )
  order("First.", "Step of one", "Step of own", "Ask two")
})

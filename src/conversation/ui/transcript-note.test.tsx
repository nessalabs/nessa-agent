// @vitest-environment jsdom
import * as React from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import {
  textContent,
  type AgentFeatures,
  type Conversation,
  type Note,
  type Turn,
} from "../model"
import { ClockProvider } from "../../clock"
import { Transcript } from "./transcript"

class TestResizeObserver {
  observe() {}
  disconnect() {}
}

const store = {
  dispatch: vi.fn(),
  getState: () => ({}),
  subscribe: () => () => {},
  replaceReducer: vi.fn(),
}

const agentFeatures: AgentFeatures = {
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
}

const note = (id: string, change: Partial<Note> = {}): Note => ({
  id,
  text: `Note ${id}`,
  author: { kind: "owner", surface: "desktop" },
  deliveryState: "recorded",
  ...change,
})

const turn = (executionId: string, asked: string, said: string): [Turn, Turn] => [
  {
    id: `${executionId}:user`,
    from: "user",
    turnId: executionId,
    receipt: "delivered",
    content: textContent(asked),
  },
  {
    id: `${executionId}:assistant`,
    from: "assistant",
    turnId: executionId,
    text: said,
    status: "completed",
    parts: [{ offset: 0, kind: "text", text: said, toolId: "", noticeId: "" }],
  },
]

function conversation(notes: Note[], turns: Turn[]): Conversation {
  return {
    id: "tab",
    serverConversationId: "server",
    title: "Notes",
    phase: "idle",
    draft: [],
    turns,
    remote: {
      artifacts: [],
      notes,
      agent: "claude",
      model: "claude-sonnet-5",
      approvalMode: "ask",
      approvalModes: [{ id: "ask", name: "Provider asks", description: "Asks." }],
      questions: [],
      running: false,
      reviewsWaiting: [],
      questionsWaiting: [],
      permissions: [],
      tools: [],
      pending: [],
      capabilities: {
        queue: true,
        steer: true,
        resume: true,
        permissions: true,
        imageInput: true,
        agentFeatures,
      },
      lifecycle: { phase: "attached" },
      queueComplete: true,
      transcriptState: "complete",
      truncated: false,
    },
  }
}

let container: HTMLDivElement
let root: Root

async function render(value: Conversation, emptyState = false) {
  await React.act(async () => {
    root.render(
      <Provider store={store as never}>
        <ClockProvider now={() => 1_000} elapsed={() => 1_000}>
          <Transcript
            conversation={value}
            ground="paper"
            animateMount={false}
            streamText={false}
            emptyState={emptyState}
            statusLabel="Ready to start"
            gatewayAvailable
            onOpenPaste={vi.fn()}
            onOpenQuote={() => {}}
          />
        </ClockProvider>
      </Provider>,
    )
  })
}

function order() {
  return [
    ...container.querySelectorAll(
      "[data-note], :not([data-note] *)[data-slot='chat-bubble']",
    ),
  ].map((element) =>
    element.hasAttribute("data-note")
      ? `note:${element.getAttribute("data-note")}`
      : (element.textContent ?? "").trim(),
  )
}

const row = (id: string) => container.querySelector(`[data-note="${id}"]`)

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  globalThis.ResizeObserver = TestResizeObserver as unknown as typeof ResizeObserver
  window.matchMedia = vi.fn().mockReturnValue({
    matches: false,
    addEventListener: vi.fn(),
    removeEventListener: vi.fn(),
  })
  Element.prototype.animate = vi.fn(() => ({ cancel: vi.fn() })) as never
  container = document.createElement("div")
  document.body.appendChild(container)
  root = createRoot(container)
})

afterEach(async () => {
  await React.act(async () => root.unmount())
  container.remove()
})

it("shows each note right after the turn or waiting input it followed, and one left before any turn or after a dropped turn first", async () => {
  const waiting: Turn = {
    id: "three:user",
    from: "user",
    turnId: "three",
    receipt: "queued",
    content: textContent("Third ask"),
  }
  const alsoWaiting: Turn = {
    id: "four:user",
    from: "user",
    turnId: "four",
    receipt: "queued",
    content: textContent("Fourth ask"),
  }
  await render(
    conversation(
      [
        note("first"),
        note("after-one", { afterTurnId: "one" }),
        note("dropped", { afterTurnId: "gone" }),
        note("between-waiting", { afterTurnId: "three" }),
        note("after-waiting", { afterTurnId: "four" }),
        note("after-two", { afterTurnId: "two" }),
        note("also-after-one", { afterTurnId: "one" }),
      ],
      [
        ...turn("one", "First ask", "First answer"),
        ...turn("two", "Second ask", "Second answer"),
        waiting,
        alsoWaiting,
      ],
    ),
  )
  expect(order()).toEqual([
    "note:first",
    "note:dropped",
    "First ask",
    "First answer",
    "note:after-one",
    "note:also-after-one",
    "Second ask",
    "Second answer",
    "note:after-two",
    "Third ask",
    "note:between-waiting",
    "Fourth ask",
    "note:after-waiting",
  ])
})

it("shows a card once, after the last words of the turn that showed it, when a message joined that turn (CHATVIEW-007)", async () => {
  const [asked, answered] = turn("one", "First ask", "Before. After.")
  const card = {
    viewId: "0123456789abcdef0123456789abcdef",
    version: "1.0",
    state: "open" as const,
    kind: "message" as const,
    message: { to: "Mia", text: "Running late." },
    actions: [{ id: "send", label: "Send", answer: "Send it." }],
    fallback: "A message to Mia is ready.",
  }
  const joined: Turn = {
    id: "joined:user",
    from: "user",
    turnId: "joined",
    receipt: "delivered",
    steeringTarget: "one",
    steeringOffset: 7,
    content: textContent("Also this"),
  }
  const answer = { ...answered, views: [card] } as Turn
  await render(conversation([], [asked, joined, answer]))
  const cards = container.querySelectorAll("[data-view]")
  expect(cards).toHaveLength(1)
  const words = container.textContent ?? ""
  expect(words.lastIndexOf("After.")).toBeLessThan(words.indexOf("Running late."))
})

it("labels each note with who left it, from where, and where it stands", async () => {
  await render(
    conversation(
      [
        note("recorded"),
        note("pending", {
          deliveryState: "pending",
          author: { kind: "grant", surface: "phone" },
        }),
        note("assigned", { deliveryState: "assigned" }),
        note("expired", { deliveryState: "retired", retiredReason: "expired" }),
        note("lost", {
          deliveryState: "retired",
          retiredReason: "permission_lost",
          author: { kind: "grant", surface: "phone" },
        }),
      ],
      [],
    ),
  )
  const label = (id: string) => row(id)?.querySelector("[data-note-label]")?.textContent
  const state = (id: string) =>
    row(id)?.querySelector("[data-note-status]")?.textContent ?? null
  expect(label("recorded")).toBe("Note")
  expect(row("recorded")?.textContent).not.toContain("desktop")
  expect(label("pending")).toBe("Note left by someone it is shared with, from phone")
  expect(row("pending")?.querySelector("bdi")?.textContent).toBe("phone")
  expect(state("recorded")).toBeNull()
  expect(state("pending")).toBe("Waiting for the next turn")
  expect(state("assigned")).toBe("Given to a turn")
  expect(state("expired")).toBe("Not delivered: expired")
  expect(state("lost")).toBe("Not delivered: sharing changed")
  expect(row("recorded")?.querySelector("[data-slot='chat-bubble']")).not.toBeNull()
  expect(row("pending")?.querySelector("[data-slot='chat-bubble']")).toBeNull()
  expect(row("recorded")?.getAttribute("role")).toBe("note")
})

it("shows a comment through a share as one line: who commented by name, then what they said", async () => {
  await render(
    conversation(
      [
        note("comment", {
          text: "the gateway side sends no close frame either",
          author: {
            kind: "grant",
            surface: "credential-1",
            person: "principal-kai",
            personName: "Kai Moreno",
          },
        }),
      ],
      [],
    ),
  )
  const comment = row("comment")
  expect(comment?.hasAttribute("data-note-comment")).toBe(true)
  expect(comment?.getAttribute("role")).toBe("note")
  expect(comment?.querySelector("[data-note-label]")?.textContent).toBe("Kai Moreno")
  expect(comment?.textContent).toContain(
    "Kai Moreno commented: the gateway side sends no close frame either",
  )
  expect(comment?.textContent).not.toContain("principal-kai")
  expect(comment?.textContent).not.toContain("credential-1")
  expect(comment?.querySelector("[data-note-status]")).toBeNull()
})

it("shows the one fallback, never the id, for a commenter the registry holds no name for", async () => {
  await render(
    conversation(
      [
        note("comment", {
          text: "left before names",
          author: { kind: "grant", surface: "credential-1", person: "principal-kai" },
        }),
      ],
      [],
    ),
  )
  const comment = row("comment")
  expect(comment?.querySelector("[data-note-label]")?.textContent).toBe("Unnamed person")
  expect(comment?.textContent).not.toContain("principal-kai")
})

it("names the reader's own comment You, as the rest of the app does", async () => {
  await render(
    conversation(
      [
        note("comment", {
          text: "mine",
          author: {
            kind: "grant",
            surface: "credential-1",
            person: "principal-kai",
            personName: "Kai Moreno",
            you: true,
          },
        }),
      ],
      [],
    ),
  )
  expect(row("comment")?.querySelector("[data-note-label]")?.textContent).toBe("You")
})

it("shows what a note says as plain text, never as markdown or markup", async () => {
  const text = "**not bold** <b>not markup</b>\n[not a link](https://example.com)"
  await render(conversation([note("plain", { text })], []))
  const said = row("plain")?.querySelector("[data-note-text]")
  expect(said?.textContent).toBe(text)
  expect(said?.querySelector("strong, b, a")).toBeNull()
})

it("is something in the conversation: a note with no turn shows instead of the welcome", async () => {
  await render(conversation([], []), true)
  expect(container.textContent).toContain("Ready to start")
  await render(conversation([note("only")], []), true)
  expect(container.textContent).not.toContain("Ready to start")
  expect(row("only")).not.toBeNull()
})

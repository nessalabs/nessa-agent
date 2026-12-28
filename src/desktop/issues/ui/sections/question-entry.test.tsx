// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it } from "vitest"
import type { IssueEntry } from "@nessa/client/internal"
import { ClockProvider } from "../../../../clock"
import {
  followWorkspace,
  loadWorkspace,
} from "../../../workspace/adapters/store/commands"
import type { DecisionSource } from "../../../workspace/application/ports"
import type { Decision } from "../../../workspace/model/decisions"
import type { OwnerAsk } from "../../../workspace/model/workspace-index"
import {
  fakeSource,
  settle,
  summary,
  testIndex,
  testStore,
} from "../../../workspace/testing"
import { DecisionsProvider } from "../../../workspace/ui/chrome/decisions-source"
import { DecisionAnswersProvider } from "../../../workspace/ui/decisions/decision-answers"
import { DecisionsHost } from "../../../workspace/ui/decisions/decisions-opening"
import {
  IssueAnswering,
  QuestionEntry,
  unbound,
  useOwnWordsAnswer,
} from "./question-entry"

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

const ask = (askId: string, extra: Partial<OwnerAsk> = {}): OwnerAsk => ({
  askId,
  question: `Question ${askId}?`,
  choices: [
    { label: `Yes ${askId}`, consequence: "It goes ahead." },
    { label: `No ${askId}`, consequence: "It stops." },
  ],
  recommended: 0,
  reason: `Why yes on ${askId}.`,
  ...extra,
})

const entry = (askId: string): IssueEntry =>
  ({
    entryId: `ent_${"0".repeat(32)}`,
    atMs: 500,
    author: { kind: "session", id: "a" },
    kind: "comment",
    body: "A question.",
    intent: "question",
    decision: { sessionId: "a", decisionId: askId },
  }) as IssueEntry

function OwnWords() {
  const own = useOwnWordsAnswer()
  if (!own) return <p data-own-state="none" />
  return (
    <div data-own-state="answering">
      <textarea
        data-own-field=""
        value={own.text}
        onChange={(event) => own.write(event.target.value)}
      />
      <button type="button" data-own-send="" onClick={() => void own.send()}>
        Send
      </button>
    </div>
  )
}

async function render({
  waiting,
  decisions = [],
  shown = "one",
  viewer = false,
}: {
  waiting?: OwnerAsk
  decisions?: readonly Decision[]
  shown?: string
  viewer?: boolean
}) {
  const index = testIndex()
  const source = fakeSource({
    ...index,
    sessions: index.sessions.map((session) =>
      session.id === "a"
        ? summary("a", "desktop", 100, waiting ? "needs-you" : "idle", {
            ...(waiting ? { ask: waiting } : {}),
          })
        : session,
    ),
  })
  const reads: DecisionSource = {
    decisions: async () => {
      const sent = sends(source)[0]?.[1] as { text: string } | undefined
      if (waiting && sent)
        return [
          {
            ask: waiting,
            askedAtMs: 1,
            outcome: {
              state: "decided",
              settledBy: "session" as const,
              atMs: 2,
              text: sent.text,
            },
          },
        ]
      return decisions
    },
    pauseAutoPick: () => Promise.resolve(true),
  }
  const store = testStore(source)
  await store.dispatch(loadWorkspace())
  store.dispatch(followWorkspace())
  await settle()
  await act(async () =>
    root.render(
      <Provider store={store}>
        <ClockProvider now={() => 120_000} elapsed={() => 120_000}>
          <DecisionsProvider source={reads}>
            <DecisionAnswersProvider>
              <IssueAnswering>
                <article data-entry="">
                  <QuestionEntry
                    project="project"
                    issueId="iss"
                    entry={entry(shown)}
                    decision={{ sessionId: "a", decisionId: shown }}
                    onOpenThread={() => {}}
                  />
                </article>
                <OwnWords />
              </IssueAnswering>
              <DecisionsHost
                host="browser"
                surface="browser"
                open={viewer}
                on={{ sessionId: "a" }}
                onClose={() => {}}
              />
            </DecisionAnswersProvider>
          </DecisionsProvider>
        </ClockProvider>
      </Provider>,
    ),
  )
  await settle()
  return source
}

function find<T extends Element = HTMLElement>(
  selector: string,
  from: ParentNode = document,
): T {
  const found = from.querySelector<T>(selector)
  if (!found) throw new Error(`nothing matches ${selector}`)
  return found
}

const entryBox = () => find("[data-entry]")
const sends = (source: ReturnType<typeof fakeSource>) =>
  source.calls.filter((call) => call[0] === "send")

async function pick(label: string, from: ParentNode = entryBox()) {
  await act(async () =>
    find<HTMLInputElement>(`[data-question-choice="${label}"] input`, from).click(),
  )
}

it("answers a short waiting question inline, sending the picked label once", async () => {
  const source = await render({ waiting: ask("one") })
  const send = find<HTMLButtonElement>("[data-question-send]")
  expect(send.disabled).toBe(true)
  expect(entryBox().textContent).toContain("Suggested")
  expect(entryBox().textContent).toContain("It goes ahead.")
  await pick("No one")
  expect(send.disabled).toBe(false)
  await act(async () => send.click())
  await settle()
  expect(sends(source)).toHaveLength(1)
  expect(JSON.stringify(sends(source)[0])).toContain("No one")
  expect(find("[data-question-state]").getAttribute("data-question-state")).toBe(
    "decided",
  )
  expect(entryBox().textContent).toContain("No one")
})

it("shares the pick and the send with the Needs you viewer", async () => {
  const source = await render({ waiting: ask("one"), viewer: true })
  await pick("No one")
  const viewer = find("[data-decisions-view]")
  expect(
    find('[data-decisions-choice="No one"]', viewer).getAttribute("aria-checked"),
  ).toBe("true")
  await act(async () => {
    find<HTMLButtonElement>("[data-question-send]").click()
    viewer.querySelector<HTMLButtonElement>("[data-decisions-send]")?.click()
  })
  await settle()
  expect(sends(source)).toHaveLength(1)
  expect(viewer.querySelector("[data-decisions-send]")).toBeNull()
})

it("opens the viewer for a question too large to answer inline", async () => {
  await render({
    waiting: ask("one", {
      choices: [
        { label: "Yes one", consequence: "It goes ahead.", pros: ["Fast"] },
        { label: "No one", consequence: "It stops." },
      ],
    }),
  })
  expect(find("[data-question-size]").getAttribute("data-question-size")).toBe("full")
  expect(entryBox().textContent).toContain("2 choices")
  expect(entryBox().textContent).toContain("suggests Yes one")
  expect(entryBox().querySelector("[data-question-open]")).not.toBeNull()
  expect(entryBox().querySelector("[data-question-send]")).toBeNull()
})

it("shows what the chat's record says once the question is no longer asked", async () => {
  await render({
    decisions: [
      {
        ask: ask("one"),
        askedAtMs: 0,
        outcome: {
          state: "decided",
          settledBy: "session" as const,
          text: "Yes one",
          choice: 0,
          atMs: 60_000,
        },
      },
    ],
  })
  const line = find("[data-question-state]")
  expect(line.getAttribute("data-question-state")).toBe("decided")
  expect(line.textContent).toContain("Decided")
  expect(line.textContent).toContain("Yes one")
})

it("says an auto-pick picked it for the person", async () => {
  await render({
    decisions: [
      {
        ask: ask("one"),
        askedAtMs: 0,
        outcome: {
          state: "decided",
          text: "Yes one",
          choice: 0,
          settledBy: "auto_pick" as const,
          atMs: 1,
        },
      },
    ],
  })
  expect(find("[data-question-state]").textContent).toContain("Picked for you")
})

it("says a replaced question was asked again in the chat", async () => {
  await render({
    decisions: [
      { ask: ask("one"), askedAtMs: 0, outcome: { state: "replaced", atMs: 1 } },
    ],
  })
  expect(find("[data-question-state]").textContent).toBe("Asked again in the chat")
})

it("says a question past the kept decisions is no longer kept", async () => {
  await render({ decisions: [] })
  expect(find("[data-question-state]").textContent).toBe(
    "This question is no longer kept",
  )
})

it("binds the issue's composer to the ask for an answer in the person's own words", async () => {
  const source = await render({ waiting: ask("one") })
  expect(find("[data-own-state]").getAttribute("data-own-state")).toBe("none")
  await act(async () => find<HTMLButtonElement>("[data-question-own]").click())
  expect(find("[data-own-state]").getAttribute("data-own-state")).toBe("answering")
  const field = find<HTMLTextAreaElement>("[data-own-field]")
  await act(async () => {
    const set = Object.getOwnPropertyDescriptor(
      HTMLTextAreaElement.prototype,
      "value",
    )?.set
    set?.call(field, "Only git log")
    field.dispatchEvent(new Event("input", { bubbles: true }))
  })
  await act(async () => find<HTMLButtonElement>("[data-own-send]").click())
  await settle()
  expect(sends(source)).toHaveLength(1)
  expect(JSON.stringify(sends(source)[0])).toContain("Only git log")
  expect(find("[data-own-state]").getAttribute("data-own-state")).toBe("none")
})

it("lets a picked choice take the answer back from the composer", async () => {
  await render({ waiting: ask("one") })
  await act(async () => find<HTMLButtonElement>("[data-question-own]").click())
  expect(find("[data-own-state]").getAttribute("data-own-state")).toBe("answering")
  await pick("Yes one")
  expect(find("[data-own-state]").getAttribute("data-own-state")).toBe("none")
})

it("lets go of the composer only for the ask whose answer went", () => {
  const a = { sessionId: "a", askId: "one" }
  const b = { sessionId: "b", askId: "two" }
  expect(unbound(a, a)).toBeNull()
  expect(unbound(b, a)).toBe(b)
  expect(unbound({ sessionId: "a", askId: "two" }, a)).toEqual({
    sessionId: "a",
    askId: "two",
  })
  expect(unbound(null, a)).toBeNull()
})

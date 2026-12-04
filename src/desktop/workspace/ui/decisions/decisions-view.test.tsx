// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it } from "vitest"
import { ClockProvider } from "../../../../clock"
import { followWorkspace, loadWorkspace } from "../../adapters/store/commands"
import type { OwnerAsk } from "../../model/workspace-index"
import { fakeSource, settle, summary, testIndex, testStore } from "../../testing"
import type { DecisionSource } from "../../application/ports"
import { DecisionsProvider } from "../chrome/decisions-source"
import { DecisionAnswersProvider } from "./decision-answers"
import { DecisionsHost, type DecisionTarget, type IssueLink } from "./decisions-opening"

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

const ask = (askId: string, undo: "easy" | "no"): OwnerAsk => ({
  askId,
  question: `Question ${askId}?`,
  summary: `What ${askId} is about.`,
  choices: [
    { label: `Yes ${askId}`, consequence: "It goes ahead.", undo },
    { label: `No ${askId}`, consequence: "It stops.", undo: "easy" },
  ],
  recommended: 0,
  reason: `Why yes on ${askId}.`,
})

async function open(
  on?: DecisionTarget,
  decisions?: DecisionSource,
  extra: { title?: string; issueLink?: IssueLink; onClose?: () => void } = {},
) {
  const index = testIndex()
  const source = fakeSource({
    ...index,
    sessions: index.sessions.map((session) =>
      session.id === "a"
        ? summary("a", "desktop", 100, "needs-you", { ask: ask("one", "easy") })
        : session.id === "b"
          ? summary("b", "desktop", 200, "needs-you", { ask: ask("two", "no") })
          : session,
    ),
  })
  const store = testStore(source)
  await store.dispatch(loadWorkspace())
  store.dispatch(followWorkspace())
  await settle()
  await act(async () =>
    root.render(
      <Provider store={store}>
        <ClockProvider now={() => 1_000} elapsed={() => 1_000}>
          <DecisionsProvider source={decisions}>
            <DecisionAnswersProvider>
              <DecisionsHost
                open
                on={on}
                onClose={extra.onClose ?? (() => {})}
                title={extra.title}
                issueLink={extra.issueLink}
              />
            </DecisionAnswersProvider>
          </DecisionsProvider>
        </ClockProvider>
      </Provider>,
    ),
  )
  return source
}

/** The one element `selector` names under `from`, or a failure saying which. */
function find<T extends Element = HTMLElement>(
  selector: string,
  from: ParentNode = document,
): T {
  const found = from.querySelector<T>(selector)
  if (!found) throw new Error(`nothing matches ${selector}`)
  return found
}

const view = () => find("[data-decisions-view]")
const sends = (source: ReturnType<typeof fakeSource>) =>
  source.calls.filter((call) => call[0] === "send")

it("opens on the named chat's decision, with its brief beside it", async () => {
  await open({ sessionId: "b" })
  expect(
    view()
      .querySelector("[data-decisions-decide]")
      ?.getAttribute("data-decisions-decide"),
  ).toBe("two")
  const brief = find("[data-decisions-brief]", view())
  expect(brief.textContent).toContain("What two is about.")
  expect(brief.textContent).toContain("Why yes on two.")
  // Its suggestion can't be undone, so that choice says so.
  expect(brief.querySelector("[data-decisions-facts]")?.textContent).toBeTruthy()
})

it("opens on a named ask, and goes to the issue it was asked on, closing first", async () => {
  const steps: string[] = []
  await open({ askId: "two" }, undefined, {
    title: "Needs you",
    onClose: () => steps.push("closed"),
    issueLink: (sessionId, askId) =>
      sessionId === "b"
        ? { label: `Open issue #4 (${askId})`, open: () => steps.push("issue") }
        : null,
  })
  expect(
    view()
      .querySelector("[data-decisions-decide]")
      ?.getAttribute("data-decisions-decide"),
  ).toBe("two")
  expect(document.querySelector('[role="dialog"] h2')?.textContent).toBe("Needs you")
  const link = find<HTMLButtonElement>("[data-decisions-issue]", view())
  expect(link.textContent).toBe("Open issue #4 (two)")
  await act(async () => link.click())
  expect(steps).toEqual(["closed", "issue"])
})

it("shows no issue link for a decision that has none", async () => {
  await open({ sessionId: "a" }, undefined, { issueLink: () => null })
  expect(view().querySelector("[data-decisions-issue]")).toBeNull()
})

it("sends nothing on a pick, and the picked label on Decide, then shows the next", async () => {
  const source = await open({ sessionId: "a" })
  const send = find<HTMLButtonElement>("[data-decisions-send]", view())
  expect(send.disabled).toBe(true)
  await act(async () =>
    find<HTMLElement>('[data-decisions-choice="No one"]', view()).click(),
  )
  expect(sends(source)).toEqual([])
  expect(send.disabled).toBe(false)
  await act(async () => send.click())
  await act(async () => settle(10))
  expect(sends(source)).toHaveLength(1)
  expect(sends(source)[0]?.[1]).toMatchObject({ sessionId: "a", text: "No one" })
  expect(
    view()
      .querySelector("[data-decisions-decide]")
      ?.getAttribute("data-decisions-decide"),
  ).toBe("two")
  expect(view().querySelector("[data-decisions-of]")?.textContent).toContain("1 / 1")
})

it("sends the person's own words for Something else", async () => {
  const source = await open({ sessionId: "a" })
  await act(async () => find<HTMLElement>("[data-decisions-choice-own]", view()).click())
  const input = find<HTMLInputElement>("[data-decisions-own]", view())
  expect(document.activeElement).toBe(input)
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(
      input,
      "Ask Dana first",
    )
    input.dispatchEvent(new Event("input", { bubbles: true }))
  })
  await act(async () => find<HTMLButtonElement>("[data-decisions-send]", view()).click())
  await act(async () => settle(10))
  expect(sends(source)[0]?.[1]).toMatchObject({ sessionId: "a", text: "Ask Dana first" })
})

it("sends the person's own words once on ⌘↵ in the field", async () => {
  const source = await open({ sessionId: "a" })
  await act(async () => find<HTMLElement>("[data-decisions-choice-own]", view()).click())
  const input = find<HTMLInputElement>("[data-decisions-own]", view())
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(
      input,
      "Ask Dana first",
    )
    input.dispatchEvent(new Event("input", { bubbles: true }))
  })
  await press("Enter", { metaKey: true })
  await act(async () => settle(10))
  expect(sends(source)).toHaveLength(1)
})

it("keeps J, K and number keys to themselves while Accept all is open", async () => {
  const source = await open({ sessionId: "a" })
  await act(async () => find<HTMLElement>("[data-decisions-accept-all]", view()).click())
  await press("j")
  await press("1")
  await press("Enter", { metaKey: true })
  await act(async () => settle(10))
  expect(sends(source)).toEqual([])
  await act(async () => find<HTMLElement>("[data-decisions-accept-all]", view()).click())
  expect(inFrontAsk()).toBe("one")
  expect(
    find<HTMLInputElement>('[data-decisions-choice="Yes one"] input', view()).checked,
  ).toBe(false)
})

it("ticks only easy-to-undo suggestions in Accept all, and sends each ticked one", async () => {
  const source = await open()
  await act(async () =>
    find<HTMLButtonElement>("[data-decisions-accept-all]", view()).click(),
  )
  const boxes = [
    ...view().querySelectorAll<HTMLInputElement>(
      '[data-decisions-accept] input[type="checkbox"]',
    ),
  ]
  expect(boxes.map((box) => box.checked)).toEqual([true, false])
  await act(async () =>
    find<HTMLButtonElement>("[data-decisions-accept-send]", view()).click(),
  )
  await act(async () => settle(10))
  expect(sends(source).map((call) => call[1])).toEqual([
    expect.objectContaining({ sessionId: "a", text: "Yes one" }),
  ])
})

it("leaves a replaced ask unticked in Accept all, so nothing unseen is sent", async () => {
  const source = await open()
  await act(async () =>
    find<HTMLButtonElement>("[data-decisions-accept-all]", view()).click(),
  )
  // Chat a's agent asks something new while the list is open: its
  // suggestion can't be undone, and the person never ticked it.
  act(() =>
    source.emit({
      kind: "session",
      session: summary("a", "desktop", 300, "needs-you", {
        ask: ask("three", "no"),
        revision: 2,
      }),
    }),
  )
  await act(async () => settle(10))
  const boxes = [
    ...view().querySelectorAll<HTMLInputElement>(
      '[data-decisions-accept] input[type="checkbox"]',
    ),
  ]
  expect(boxes.map((box) => box.checked)).toEqual([false, false])
  expect(find<HTMLButtonElement>("[data-decisions-accept-send]", view()).disabled).toBe(
    true,
  )
})

it("moves focus to the next decision's choices after Decide", async () => {
  await open({ sessionId: "a" })
  await act(async () => find('[data-decisions-choice="No one"]', view()).click())
  await act(async () => find<HTMLButtonElement>("[data-decisions-send]", view()).click())
  await act(async () => settle(10))
  const next = find('[data-decisions-decide="two"]', view())
  expect(next.contains(document.activeElement)).toBe(true)
  expect(document.activeElement?.tagName).toBe("INPUT")
})

it("shows auto-pick's countdown and Wait for me beside the choices", async () => {
  const pauses: [string, string, boolean][] = []
  const decisions: DecisionSource = {
    decisions: async () => [
      {
        ask: ask("one", "easy"),
        askedAtMs: 0,
        outcome: { state: "waiting" },
        autoPick: { state: "due", atMs: 1_000 + 65_000 },
      },
    ],
    pauseAutoPick: async (sessionId, askId, paused) => {
      pauses.push([sessionId, askId, paused])
      return true
    },
  }
  await open({ sessionId: "a" }, decisions)
  await act(async () => settle(10))
  const line = find("[data-decisions-decide] [data-auto-pick-line]", view())
  expect(line.getAttribute("data-auto-pick-line")).toBe("due")
  await act(async () =>
    find<HTMLButtonElement>('[data-auto-pick-hold="pause"]', line).click(),
  )
  await act(async () => settle(10))
  expect(pauses).toEqual([["a", "one", true]])
})

const press = (key: string, more: KeyboardEventInit = {}) =>
  act(async () => {
    ;(document.activeElement ?? view()).dispatchEvent(
      new KeyboardEvent("keydown", { key, bubbles: true, ...more }),
    )
  })

const inFrontAsk = () =>
  view().querySelector("[data-decisions-decide]")?.getAttribute("data-decisions-decide")

it("counts k / n and steps with J and K, without wrapping", async () => {
  await open({ sessionId: "a" }, undefined, { title: "Needs you" })
  expect(find("[data-decisions-of]", view()).textContent).toBe("1 / 2")
  expect(
    find<HTMLButtonElement>('[data-decisions-step="previous"]', view()).disabled,
  ).toBe(true)
  await press("j")
  expect(inFrontAsk()).toBe("two")
  expect(find("[data-decisions-of]", view()).textContent).toContain("2 / 2")
  expect(find<HTMLButtonElement>('[data-decisions-step="next"]', view()).disabled).toBe(
    true,
  )
  await press("j")
  expect(inFrontAsk()).toBe("two")
  await act(async () =>
    find<HTMLButtonElement>('[data-decisions-step="previous"]', view()).click(),
  )
  expect(inFrontAsk()).toBe("one")
})

it("picks a choice with its number key and sends with ⌘↵", async () => {
  const source = await open({ sessionId: "a" })
  await press("2")
  expect(
    find<HTMLInputElement>('[data-decisions-choice="No one"] input', view()).checked,
  ).toBe(true)
  expect(sends(source)).toEqual([])
  await press("Enter", { metaKey: true })
  await act(async () => settle(10))
  expect(sends(source)[0]?.[1]).toMatchObject({ sessionId: "a", text: "No one" })
})

it("lists each choice's facts under it, and says what the agent suggests and why", async () => {
  await open({ sessionId: "b" })
  expect(
    view().querySelector('[data-decisions-choice="Yes two"] [data-decisions-facts]'),
  ).not.toBeNull()
  expect(find("[data-decisions-reason]", view()).textContent).toBe(
    "Claude suggests Yes two: Why yes on two.",
  )
})

it("gives a kept answer in the person's own words back in its field on Change", async () => {
  const index = testIndex()
  const field = (key: string) => ({
    key,
    prompt: `Which ${key}?`,
    multiSelect: false,
    freeText: true,
    required: false,
    options: [{ value: `${key}-a`, label: `${key} A` }],
  })
  const source = fakeSource({
    ...index,
    sessions: index.sessions.map((session) =>
      session.id === "a"
        ? summary("a", "desktop", 100, "needs-you", {
            questions: [
              {
                key: "k1",
                executionId: "e1",
                questionId: "q1",
                message: "Two things",
                questions: [field("scope"), field("when")],
              },
            ],
          })
        : session,
    ),
  })
  const store = testStore(source)
  await store.dispatch(loadWorkspace())
  store.dispatch(followWorkspace())
  await settle()
  await act(async () =>
    root.render(
      <Provider store={store}>
        <ClockProvider now={() => 1_000} elapsed={() => 1_000}>
          <DecisionsProvider source={undefined}>
            <DecisionAnswersProvider>
              <DecisionsHost open on={{ sessionId: "a" }} onClose={() => {}} />
            </DecisionAnswersProvider>
          </DecisionsProvider>
        </ClockProvider>
      </Provider>,
    ),
  )
  const first = JSON.stringify(["k1", "scope"])
  const page = () => find(`[data-decisions-decide='${first}']`, view())
  await act(async () => find<HTMLElement>("[data-decisions-choice-own]", page()).click())
  const input = find<HTMLInputElement>("[data-decisions-own]", page())
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(
      input,
      "Only the API",
    )
    input.dispatchEvent(new Event("input", { bubbles: true }))
  })
  await act(async () => find<HTMLButtonElement>("[data-decisions-send]", page()).click())
  await act(async () =>
    find<HTMLElement>(`[data-decisions-row='${first}']`, view()).click(),
  )
  await act(async () =>
    find<HTMLButtonElement>("[data-decisions-change]", page()).click(),
  )
  expect(find<HTMLInputElement>("[data-decisions-own]", page()).value).toBe(
    "Only the API",
  )
})

import { describe, expect, it } from "vitest"
import {
  actPhrase,
  answeredOf,
  browserHead,
  foldedLine,
  namedElements,
  stepRow,
  type BrowserAsk,
  type BrowserElement,
  type BrowserSaid,
  type BrowserStep,
  type BrowserStepKind,
} from "./browser-ask"

const text = (said: BrowserSaid) =>
  said.map((part) => (typeof part === "string" ? part : part.name)).join("")

const act = (...steps: BrowserStep[]): BrowserAsk => ({
  tool: "browser_act",
  site: "expenses.test",
  sites: [],
  tabs: [],
  tab: "web:2",
  document: "doc:7",
  request: "act-1",
  steps,
})

const labels = new Map<number, BrowserElement>([
  [1, { element: 1, role: "INPUT", name: "Description", hidden: false }],
  [2, { element: 2, role: "INPUT", name: "Amount", hidden: false }],
  [3, { element: 3, role: "BUTTON", name: "Submit", hidden: false }],
  [
    4,
    { element: 4, role: "BUTTON", name: "Pay $5,000", labelled: "Cancel", hidden: false },
  ],
])

describe("browser cards", () => {
  it("[BROWSER-037|test|card-words-per-tool] words the head from the typed ask, per tool", () => {
    const base = { sites: [], tabs: [], steps: [] }
    expect(
      text(browserHead({ ...base, tool: "browser_read", site: "wiki.test" }, "Codex")),
    ).toBe("Codex wants to read wiki.test")
    expect(
      text(browserHead({ ...base, tool: "browser_tabs", sites: ["wiki.test"] }, "Codex")),
    ).toBe("Codex wants to see your open tabs")
    expect(
      text(
        browserHead(
          { ...base, tool: "browser_navigate", site: "expenses.test" },
          "Codex",
        ),
      ),
    ).toBe("Codex wants to open expenses.test")
    expect(
      text(
        browserHead(
          act(
            { kind: "type", element: 1, text: "Team dinner" },
            { kind: "type", element: 2, text: "84.20" },
          ),
          "Codex",
          labels,
        ),
      ),
    ).toBe("Codex wants to fill in a form on expenses.test")
    expect(text(browserHead(act({ kind: "click", element: 3 }), "Codex", labels))).toBe(
      "Codex wants to click Submit on expenses.test",
    )
  })

  it("[BROWSER-037|test|act-names-most-serious-step] never hides a click behind filling in a form", () => {
    const steps: BrowserStep[] = [
      { kind: "type", element: 1, text: "Team dinner" },
      { kind: "click", element: 4 },
    ]
    expect(text(actPhrase(act(...steps), labels))).toBe(
      "fill in a form and click Pay $5,000",
    )
    expect(text(actPhrase(act(...steps), undefined))).toBe(
      "fill in a form and click something without a name",
    )
    expect(
      text(
        actPhrase(
          act({ kind: "click", element: 3 }, { kind: "press", key: "Enter" }),
          labels,
        ),
      ),
    ).toBe("take 2 steps")
    const kinds: BrowserStepKind[] = [
      "click",
      "type",
      "press",
      "scroll",
      "select",
      "waitForLoad",
    ]
    for (const first of kinds)
      for (const second of kinds) {
        const phrase = text(
          actPhrase(
            act({ kind: first, element: 1, key: "Enter" }, { kind: second, element: 2 }),
            labels,
          ),
        )
        const serious = [first, second].some(
          (kind) => kind === "click" || kind === "press",
        )
        expect(
          phrase.includes("click") ||
            phrase.includes("press") ||
            phrase.includes("steps"),
        ).toBe(serious)
      }
  })

  it("[BROWSER-039|test|steps-use-page-names] rows name what the page calls each element, or its number", () => {
    const typed = stepRow({ kind: "type", element: 1, text: "Team dinner" }, labels, true)
    expect(text(typed.lead)).toBe("Description")
    expect(typed.value).toBe("Team dinner")
    expect(text(stepRow({ kind: "type", element: 9 }, labels, true).lead)).toBe("A field")
    const click = stepRow({ kind: "click", element: 9 }, labels, false)
    expect([text(click.lead), text(click.said)]).toEqual([
      "Then",
      "Click something without a name",
    ])
    expect(text(stepRow({ kind: "press", key: "Enter" }, labels, true).lead)).toBe(
      "Press",
    )
    expect(
      stepRow({ kind: "type", element: 1, text: "x", omitted: 40 }, labels, true).more,
    ).toBe(40)
    expect(text(stepRow({ kind: "scroll", deltaY: -200 }, labels, true).said)).toBe("up")
    expect(
      namedElements(
        act(
          { kind: "type", element: 2 },
          { kind: "click", element: 2 },
          { kind: "click", element: 3 },
        ),
      ),
    ).toEqual([2, 3])
  })

  it("[BROWSER-038|test|folded-from-result] folds from the tool result alone", () => {
    expect(answeredOf({ outcome: "ok", asked: "allowed_once" })).toBe("allowed_once")
    expect(answeredOf({ error: "denied", asked: "denied" })).toBe("denied")
    expect(answeredOf({ error: "review_ended", asked: "ended" })).toBe("ended")
    expect(answeredOf({ error: "denied" })).toBeUndefined()
    expect(answeredOf({ outcome: "ok" })).toBeUndefined()
    expect(answeredOf(Object.create({ asked: "allowed_once" }))).toBeUndefined()
    expect(
      text(foldedLine("browser_act", "allowed_once", "Codex", "expenses.test")),
    ).toBe("You allowed Codex to use expenses.test once")
    expect(text(foldedLine("browser_read", "denied", "Codex", "wiki.test"))).toBe(
      "You didn’t let Codex read wiki.test",
    )
    expect(text(foldedLine("browser_tabs", "allowed_always", "Codex", "wiki.test"))).toBe(
      "You allowed Codex to see your open tabs from now on",
    )
  })
})

import { describe, expect, it } from "vitest"
import { dayLabel } from "../../model/day-label"
import {
  ago,
  answerLabel,
  answeredHead,
  decisionsByDay,
  decisionLine,
  left,
  stateLabel,
  stateOf,
  toDecide,
  decisionsFiltered,
  decisionsInOrder,
  filterFor,
  type Decision,
  type DecisionOutcome,
} from "./decisions"

const minute = 60_000
const now = 100 * minute

function decision(askId: string, askedAt: number, outcome: DecisionOutcome): Decision {
  return {
    ask: {
      askId,
      question: `Question ${askId}?`,
      choices: [
        { label: "Ship", consequence: "Goes out today." },
        { label: "Wait", consequence: "Goes out Monday." },
      ],
      recommended: 0,
      reason: "It is ready.",
    },
    askedAtMs: askedAt * minute,
    outcome,
  }
}

const waiting = decision("w", 90, { state: "waiting" })
const decided = decision("d", 95, {
  state: "decided",
  settledBy: "chat" as const,
  text: "Wait",
  choice: 1,
  atMs: 96 * minute,
})
const ownWords = decision("o", 80, {
  state: "decided",
  settledBy: "chat" as const,
  text: "Neither",
  atMs: 81 * minute,
})
const replaced = decision("r", 85, { state: "replaced", atMs: 90 * minute })

describe("decisions", () => {
  it("list what waits first, then in the gateway's order, whatever their clocks say", () => {
    // Newest first as the gateway lists them; the oldest was asked by a clock ahead.
    const clockAhead = decision("c", 99, { state: "replaced", atMs: 99 * minute })
    expect(
      decisionsInOrder([decided, replaced, waiting, ownWords, clockAhead]).map(
        (each) => each.ask.askId,
      ),
    ).toEqual(["w", "d", "r", "o", "c"])
  })
  it("filter To decide to what waits, and Decided to everything settled, replaced too", () => {
    const all = [waiting, decided, replaced, ownWords]
    expect(decisionsFiltered(all, "waiting")).toEqual([waiting])
    expect(decisionsFiltered(all, "decided")).toEqual([decided, replaced, ownWords])
    expect(decisionsFiltered(all, "all")).toEqual(all)
  })

  it("open the dialog on To decide only for a waiting decision", () => {
    expect(filterFor(waiting)).toBe("waiting")
    expect(filterFor(decided)).toBe("all")
    expect(filterFor(undefined)).toBe("all")
  })

  it("[DHLP-002|test|screening-not-to-decide] say a question the helper is still reading is Screening, and never count it to decide", () => {
    const screening: Decision = {
      ...waiting,
      ask: { ...waiting.ask, askId: "s", screeningDeadlineMs: now + minute },
    }
    const shown: Decision = {
      ...screening,
      ask: { ...screening.ask, askId: "shown", shownAtMs: now },
    }
    const all = [decided, screening, shown]
    expect(all.map(stateOf)).toEqual(["decided", "screening", "waiting"])
    expect(toDecide(all)).toBe(1)
    expect(decisionLine(screening, now)).toBe("Screening…")
    expect(stateLabel(screening)).toBe("Screening…")
    expect(stateLabel(shown)).toBe("Waiting on you")
    expect(decisionsFiltered(all, "waiting")).toEqual([shown])
    expect(decisionsFiltered(all, "decided")).toEqual([decided])
    expect(decisionsInOrder(all)).toEqual([shown, screening, decided])
    expect(filterFor(screening)).toBe("all")
  })

  it("name the helper as the one who sent a question back only when it did", () => {
    const returned = (settledBy: "helper" | "pill") =>
      decision("b", 90, { state: "returned", reason: "Rule.", settledBy, atMs: now })
    expect(stateLabel(returned("helper"))).toBe("Sent back by the helper")
    expect(decisionLine(returned("helper"), now)).toBe(
      "Sent back by the helper · just now",
    )
    expect(stateLabel(returned("pill"))).toBe("Sent back")
  })

  it("say the answer as the choice it named, or the person's own words", () => {
    expect(answerLabel(decided)).toBe("Wait")
    expect(answerLabel(ownWords)).toBe("Your own words")
    expect(answerLabel(waiting)).toBeUndefined()
  })

  it("say in one line where each stands", () => {
    expect(decisionLine(waiting, now)).toBe("Waiting on you · asked 10m ago")
    expect(decisionLine(decided, now)).toBe("Wait · 4m ago")
    expect(decisionLine(replaced, now)).toBe("Replaced by a newer question")
  })

  it("say when auto-pick will pick, that it is paused, or that it picked", () => {
    expect(
      decisionLine({ ...waiting, autoPick: { state: "due", atMs: now + 65_000 } }, now),
    ).toBe("Waiting on you · auto-picks in 1:05")
    expect(decisionLine({ ...waiting, autoPick: { state: "paused" } }, now)).toBe(
      "Waiting on you · auto-pick paused",
    )
    const picked = {
      ...decided,
      outcome: {
        state: "decided",
        text: "Wait.",
        choice: 1,
        settledBy: "auto_pick" as const,
        atMs: now - minute,
      },
    } as const
    expect(decisionLine(picked, now)).toBe("Auto-picked Wait · 1m ago")
    expect(stateLabel(picked)).toBe("Auto-picked")
    expect(stateLabel(decided)).toBe("Decided")
  })

  it("count down in minutes and seconds, then hours, and stop at zero", () => {
    expect(left(now + 4 * minute + 5_000, now)).toBe("4:05")
    expect(left(now + 59 * minute + 59_000, now)).toBe("59:59")
    expect(left(now + 125 * minute, now)).toBe("2h 5m")
    expect(left(now + 1, now)).toBe("0:01")
    expect(left(now - minute, now)).toBe("0:00")
  })

  it("say how long ago in the units a list uses", () => {
    expect(ago(now, now)).toBe("just now")
    expect(ago(now - 3 * 60 * minute, now)).toBe("3h ago")
    expect(ago(now - 49 * 60 * minute, now)).toBe("2d ago")
    // A clock that runs behind never says a time to come.
    expect(ago(now + minute, now)).toBe("just now")
  })
})

describe("the decisions dialog's list", () => {
  const noon = new Date(2026, 10, 20, 12, 0).getTime()
  const at = (day: number, hour: number) => new Date(2026, 10, day, hour, 0).getTime()

  it("heads each day by its name, and keeps waiting ones on top", () => {
    expect(dayLabel(at(20, 1), noon)).toBe("Today")
    expect(dayLabel(at(19, 23), noon)).toBe("Yesterday")
    expect(dayLabel(at(1, 9), noon)).not.toBe("Yesterday")
    const asked = (askId: string, atMs: number, outcome: DecisionOutcome) => ({
      ...decision(askId, 0, outcome),
      askedAtMs: atMs,
    })
    const groups = decisionsByDay(
      [
        asked("old-waiting", at(19, 9), { state: "waiting" }),
        asked("today", at(20, 9), { state: "replaced", atMs: at(20, 10) }),
        asked("yesterday", at(19, 8), { state: "replaced", atMs: at(19, 10) }),
      ],
      noon,
    )
    expect(
      groups.map((group) => [group.day, group.decisions.map((d) => d.ask.askId)]),
    ).toEqual([
      ["Yesterday", ["old-waiting", "yesterday"]],
      ["Today", ["today"]],
    ])
  })

  it("says how an answered decision was answered", () => {
    const by = (outcome: DecisionOutcome) => answeredHead(decision("a", 0, outcome))
    expect(
      by({
        state: "decided",
        settledBy: "chat" as const,
        text: "Wait",
        choice: 1,
        atMs: 0,
      }),
    ).toBe("You chose Wait")
    expect(
      by({ state: "decided", settledBy: "chat" as const, text: "Later", atMs: 0 }),
    ).toBe("You answered in your own words")
    expect(
      by({
        state: "decided",
        text: "Ship",
        choice: 0,
        settledBy: "auto_pick" as const,
        atMs: 0,
      }),
    ).toBe("Auto-picked Ship")
    expect(by({ state: "waiting" })).toBeUndefined()
  })
})

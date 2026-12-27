import { expect, it } from "vitest"
import { summary } from "../testing"
import {
  acceptable,
  acceptedByDefault,
  answerText,
  folderWords,
  maySendForPerson,
  toPick,
  optionFacts,
  queueGroups,
  questionsWaitingIn,
  stakesOf,
  waitingDecisions,
} from "./waiting-decisions"
import type { OwnerAsk, OwnerAskChoice, SessionStatus } from "./workspace-index"

const ask = (askId: string, extra: Partial<OwnerAsk> = {}): OwnerAsk => ({
  askId,
  question: `Question ${askId}?`,
  choices: [
    { label: "Ship", consequence: "It goes out.", undo: "easy" },
    { label: "Wait", consequence: "It waits.", undo: "costly" },
  ],
  recommended: 0,
  reason: "Nothing else waits on it.",
  ...extra,
})

it("queues every asked chat, longest waiting first, and leaves out access requests", () => {
  const decisions = waitingDecisions([
    summary("late", "c", 300, "needs-you", { ask: ask("a") }),
    summary("none", "c", 100),
    summary("early", "c", 200, "needs-you", { ask: ask("b"), now: "  Migrating  " }),
    summary("access", "c", 50, "needs-you", {
      ask: ask("c", { access: { mode: "full", grants: [] } }),
    }),
  ])
  expect(decisions.map((each) => each.sessionId)).toEqual(["early", "late"])
  expect(decisions[0]).toMatchObject({ doing: "Migrating", askedAtMs: 200 })
  expect(decisions[1]).not.toHaveProperty("doing")
})

it("sends a choice's label, with a note after it, or the person's own words", () => {
  const held = ask("a")
  expect(answerText(held, { choice: 1 })).toBe("Wait")
  expect(answerText(held, { choice: 0, note: "  after lunch " })).toBe(
    "Ship. after lunch",
  )
  expect(answerText(held, { own: "  Neither, ask Dana " })).toBe("Neither, ask Dana")
  expect(answerText(held, { own: "   " })).toBeUndefined()
  expect(answerText(held, { choice: 5 })).toBeUndefined()
})

it("[REVIEW-010|unit|folder-goes-with-the-answer] sends a folder with the choice that asks for one, and never the choice alone", () => {
  const [ship, later] = ask("a").choices
  const held = ask("a", { choices: [{ ...ship!, picks: "folder" }, later!] })
  const words = folderWords({
    path: "/Users/sam/code",
    machineId: "local",
    machineName: "This Mac",
  })
  expect(answerText(held, { choice: 0 })).toBeUndefined()
  expect(answerText(held, { choice: 0, note: "  " })).toBeUndefined()
  expect(answerText(held, { choice: 0, note: words })).toBe(
    "Ship. /Users/sam/code on my computer",
  )
  expect(
    folderWords({ path: "/root/code", machineId: "box-1", machineName: "Boat" }),
  ).toBe("/root/code on Boat")
  expect(toPick(held, { choice: 0 })).toBe(0)
  expect(toPick(held, { choice: 0, note: words })).toBeUndefined()
  expect(toPick(held, { choice: 1 })).toBeUndefined()
  expect(toPick(held, undefined)).toBeUndefined()
})

it("[REVIEW-010|unit|only-the-person-sends-it] leaves a suggested folder out of Accept all", () => {
  const [ship, later] = ask("a").choices
  const picks = { ...ship!, picks: "folder" as const }
  const [waiting] = waitingDecisions([
    summary("a", "c", 1, "needs-you", { ask: ask("a", { choices: [picks, later!] }) }),
  ])
  expect(maySendForPerson(ship)).toBe(true)
  expect(maySendForPerson(picks)).toBe(false)
  expect(acceptable(waiting!)).toBe(false)
  expect(acceptedByDefault(waiting!)).toBe(false)
})

it("ticks a suggestion for Accept all only when it is easy to undo", () => {
  const decide = (recommended: number, undo?: "easy" | "costly" | "no") =>
    acceptedByDefault(
      waitingDecisions([
        summary("a", "c", 1, "needs-you", {
          ask: ask("a", {
            recommended,
            choices: [
              { label: "One", consequence: "", ...(undo ? { undo } : {}) },
              { label: "Two", consequence: "", undo: "easy" },
            ],
          }),
        }),
      ])[0]!,
    )
  expect(decide(0, "easy")).toBe(true)
  expect(decide(0, "costly")).toBe(false)
  expect(decide(0, "no")).toBe(false)
  expect(decide(0)).toBe(false)
})

it("compares options only on the facts the agent gave, and undo only when it differs", () => {
  expect(optionFacts(ask("a"))).toEqual(["consequence", "undo"])
  expect(
    optionFacts(
      ask("b", {
        choices: [
          {
            label: "One",
            consequence: "",
            undo: "easy",
            pros: ["Fast"],
            effort: "small",
          },
          { label: "Two", consequence: "", undo: "easy", cons: ["Slow"] },
        ],
      }),
    ),
  ).toEqual(["consequence", "pros", "cons", "effort"])
})

const statuses: readonly SessionStatus[] = ["running", "needs-you", "idle"]
const undos: readonly (OwnerAskChoice["undo"] | "none")[] = [
  "easy",
  "costly",
  "no",
  undefined,
  "none",
]

const stands = statuses.flatMap((status) =>
  undos.flatMap((undo) => [1, 2].map((at) => ({ status, undo, at }))),
)

it("[DPILL-012|test|blocked-and-irreversible-first] [DPILL-012|test|blocked-before-running] [DPILL-012|test|oldest-first-within] orders every pair and triple of asks by stakes, then oldest first", () => {
  const shapes = stands.flatMap((one) =>
    stands.flatMap((two) => [
      [one, two],
      ...stands.slice(0, 12).map((three) => [one, two, three]),
    ]),
  )
  for (const shape of shapes) {
    const sessions = shape.map((stand, at) =>
      summary(`s${at}`, "c", stand.at, stand.status === "idle" ? "idle" : "needs-you", {
        ...(stand.status === "running" ? { running: true as const } : {}),
        ask: ask(`a${at}`, {
          choices: [
            {
              label: "Ship",
              consequence: "It goes out.",
              ...(stand.undo && stand.undo !== "none" ? { undo: stand.undo } : {}),
            },
            { label: "Wait", consequence: "It waits.", undo: "easy" },
          ],
          recommended: stand.undo === "none" ? -1 : 0,
        }),
      }),
    )
    const queue = waitingDecisions(sessions)
    expect(queue).toHaveLength(shape.length)
    const expected = (index: number) => {
      const stand = shape[index]
      if (stand.status === "running") return 3
      return stand.undo === "no" ? 0 : 1
    }
    for (const decision of queue)
      expect(stakesOf(decision)).toBe(expected(Number(decision.sessionId.slice(1))))
    for (let at = 1; at < queue.length; at += 1) {
      const before = queue[at - 1]
      const after = queue[at]
      const order =
        stakesOf(before) - stakesOf(after) || before.askedAtMs - after.askedAtMs
      expect(order).toBeLessThanOrEqual(0)
      if (order === 0)
        expect(Number(before.sessionId.slice(1))).toBeLessThan(
          Number(after.sessionId.slice(1)),
        )
    }
  }
})

it("[DSCR-006|test|rule-basis-read-live] [PRUL-009|test|ui-rule-questions-group] puts a rule question after the asks that hold up an agent, before those that do not, even when running", () => {
  const rule = ask("rule", { kind: "rule" })
  const runningRule = ask("rule-running", { kind: "rule" })
  const blocked = (id: string, extra: Parameters<typeof summary>[4]) =>
    summary(id, "c", 1, "needs-you", extra)
  const queue = waitingDecisions([
    blocked("calm", { running: true, ask: ask("calm") }),
    blocked("rule-running", { running: true, ask: runningRule }),
    blocked("rule", { ask: rule }),
    blocked("urgent", { ask: ask("urgent") }),
  ])
  expect(queue.map((each) => each.sessionId)).toEqual([
    "urgent",
    "rule-running",
    "rule",
    "calm",
  ])
  expect(queue.map(stakesOf)).toEqual([1, 2, 2, 3])
  const groups = queueGroups(queue)
  expect(groups.urgent.map((each) => each.sessionId)).toEqual(["urgent"])
  expect(groups.ruleQuestions.map((each) => each.sessionId)).toEqual([
    "rule-running",
    "rule",
  ])
  expect(groups.calm.map((each) => each.sessionId)).toEqual(["calm"])
  expect(acceptedByDefault(groups.ruleQuestions[0]!)).toBe(false)
})

it("[DSCR-009|test|overview] counts each waiting question in a project once, two in one chat as two and pages of one question as one", () => {
  const row = (sessionId: string, item: string, channelId = "p") => ({
    sessionId,
    item,
    channelId,
  })
  expect(
    questionsWaitingIn(
      [
        row("c1", "q1"),
        row("c1", "q2"),
        row("c1", "q2"),
        row("c2", "q3"),
        row("c3", "q4", "other"),
      ],
      "p",
    ),
  ).toBe(3)
})

import { describe, expect, it } from "vitest"
import { reachableStates } from "../../model/check-reachable"
import {
  emptyBook,
  factsOf,
  freshMs,
  stepFacts,
  wantsRead,
  type ChatCode,
  type ChatPull,
  type FactsBook,
  type FactsEvent,
  type PullAnswer,
} from "./chat-facts"

const code = (branch: string | null): ChatCode => ({
  kind: "repository",
  name: "app",
  github: "o/app",
  branch,
  files: 1,
  additions: 2,
  deletions: 3,
})
const pullOf = (number: number, more: Partial<ChatPull> = {}): PullAnswer => ({
  kind: "found",
  pull: {
    number,
    url: `https://github.com/o/app/pull/${number}`,
    state: "open",
    review: "approved",
    checks: "pass",
    runs: [],
    checksComplete: true,
    mergeable: "ready",
    ...more,
  },
})

const branches = { one: 1, two: 2 } as const
const codes: readonly ChatCode[] = [
  code("one"),
  code("two"),
  code(null),
  { ...code("one"), github: null } as ChatCode,
  { kind: "none" },
]
const chats = ["a", "b"] as const
const mostReads = 3

const answersFor = (held: ChatCode | null): readonly PullAnswer[] => {
  const branch = held?.kind === "repository" ? held.branch : null
  const number = branch === "one" || branch === "two" ? branches[branch] : 9
  return [pullOf(number), { kind: "none" }, { kind: "signedOut" }]
}

const reached = reachableStates<FactsBook, FactsEvent>({
  initial: emptyBook,
  actions: (book) => [
    ...(book.reads < mostReads
      ? chats.map((chat) => ({ kind: "asked", chat }) as const)
      : []),
    ...chats.flatMap((chat) =>
      Array.from({ length: book.reads }, (_, at) => at + 1).flatMap((read) => [
        { kind: "failed", chat, read, at: 0 } as const,
        ...codes.map(
          (each) => ({ kind: "code", chat, read, code: each, at: 0 }) as const,
        ),
        ...answersFor(factsOf(book, chat).code).map(
          (answer) => ({ kind: "pull", chat, read, answer, at: 0 }) as const,
        ),
      ]),
    ),
  ],
  step: (book, event) => stepFacts(book, event),
  key: ({ reads, signIn, chats: held }) =>
    JSON.stringify([reads, signIn, [...held].sort(([a], [b]) => (a < b ? -1 : 1))]),
  maxStates: 60_000,
})

describe("what the window read of a chat", () => {
  it("[CHATCARD-002|unit|branch] never holds a pull request of another branch or repository", () => {
    expect(reached.truncated).toBe(false)
    for (const { state } of reached.states)
      for (const facts of state.chats.values()) {
        if (facts.pull?.kind !== "found") continue
        const branch = facts.code?.kind === "repository" ? facts.code.branch : null
        expect(branch === "one" || branch === "two").toBe(true)
        expect(facts.pull.pull.number).toBe(branches[branch as "one" | "two"])
        expect(facts.code?.kind === "repository" && facts.code.github).toBe("o/app")
      }
  })

  it("[CHATCARD-002|unit|late] an answer of an earlier read, or a second one, changes nothing", () => {
    for (const { state } of reached.states)
      for (const chat of chats) {
        const facts = factsOf(state, chat)
        for (let read = 1; read <= state.reads; read += 1) {
          if (facts.reading && facts.read === read) continue
          expect(stepFacts(state, { kind: "failed", chat, read, at: 1 })).toBe(state)
          expect(
            stepFacts(state, { kind: "code", chat, read, code: code("two"), at: 1 }),
          ).toBe(state)
          expect(
            stepFacts(state, { kind: "pull", chat, read, answer: pullOf(9), at: 1 }),
          ).toBe(state)
        }
      }
  })

  it("[CHATCARD-002|unit|signed-out] signing out of GitHub drops every pull request held or on its way", () => {
    let dropped = 0
    for (const { state } of reached.states)
      for (const chat of chats) {
        const { read } = factsOf(state, chat)
        const next = stepFacts(state, {
          kind: "pull",
          chat,
          read,
          answer: { kind: "signedOut" },
          at: 1,
        })
        if (next.signIn === state.signIn) continue
        dropped += 1
        for (const facts of next.chats.values())
          expect(facts.pull?.kind).not.toBe("found")
        for (const other of chats) {
          const held = factsOf(next, other)
          if (!held.reading) continue
          const later = stepFacts(next, {
            kind: "pull",
            chat: other,
            read: held.read,
            answer: pullOf(9),
            at: 2,
          })
          expect(factsOf(later, other).pull).toBeNull()
        }
      }
    expect(dropped).toBeGreaterThan(0)
  })

  it("[CHATCARD-002|unit|keeps] a failed read keeps what an earlier one told", () => {
    for (const { state } of reached.states)
      for (const chat of chats) {
        const before = factsOf(state, chat)
        const after = factsOf(
          stepFacts(state, { kind: "failed", chat, read: before.read, at: 1 }),
          chat,
        )
        expect(after.code).toBe(before.code)
        expect(after.pull).toBe(before.pull)
      }
  })

  it("[CHATCARD-008|unit|bounded] keeps the chats read last and drops answers for the others", () => {
    let book = emptyBook
    for (const chat of ["a", "b", "c"]) book = stepFacts(book, { kind: "asked", chat }, 2)
    expect([...book.chats.keys()]).toEqual(["b", "c"])
    expect(stepFacts(book, { kind: "failed", chat: "a", read: 1, at: 1 }, 2)).toBe(book)
  })

  it("[CHATCARD-008|unit|fresh] reads again only once the last read is old", () => {
    const readWith = (answer: PullAnswer | null) => {
      const asked = stepFacts(emptyBook, { kind: "asked", chat: "a" })
      expect(wantsRead(factsOf(asked, "a"), Number.MAX_SAFE_INTEGER)).toBe(false)
      const coded = stepFacts(asked, {
        kind: "code",
        chat: "a",
        read: 1,
        code: code("one"),
        at: 0,
      })
      return factsOf(
        stepFacts(
          coded,
          answer
            ? { kind: "pull", chat: "a", read: 1, answer, at: 0 }
            : { kind: "failed", chat: "a", read: 1, at: 0 },
        ),
        "a",
      )
    }
    const cases: readonly [PullAnswer | null, number][] = [
      [pullOf(1), freshMs.settled],
      [{ kind: "none" }, freshMs.settled],
      [pullOf(1, { checks: "pending" }), freshMs.moving],
      [pullOf(1, { mergeable: "checking" }), freshMs.moving],
      [pullOf(1, { state: "merged", checks: "pending" }), freshMs.settled],
      [{ kind: "signedOut" }, freshMs.retry],
      [null, freshMs.retry],
    ]
    for (const [answer, fresh] of cases) {
      expect(wantsRead(readWith(answer), fresh - 1)).toBe(false)
      expect(wantsRead(readWith(answer), fresh)).toBe(true)
    }
    expect(wantsRead(factsOf(emptyBook, "a"), 0)).toBe(true)
  })
})

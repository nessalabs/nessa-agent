import { expect, it } from "vitest"
import { checkReachable } from "../../model/check-reachable"
import { beginParts, stepParts, type Parts, type PartsEvent } from "./parts"
import type { Part } from "./scorecard"

const partAt = (question: string, at: number): Part<string> => ({
  items: [`${question}${at}`],
  more: at < 2 ? { left: 2 - at, cursor: `after-${at}` } : null,
})
const firsts = { a: partAt("a", 0), b: partAt("b", 0) }
type Question = keyof typeof firsts
interface Out {
  readonly id: number
  readonly question: Question
  readonly cursor: string
}
interface World {
  readonly state: Parts<string>
  readonly question: Question
  readonly out: readonly Out[]
  readonly pressed: number
  readonly turned: number
}
type Rule = (state: Parts<string>, event: PartsEvent<string>) => Parts<string>
type Step =
  | { readonly do: "press" }
  | { readonly do: "turn"; readonly question: Question }
  | { readonly do: "answer" | "refuse"; readonly to: Out }

const nextPart = ({ question, cursor }: Out) =>
  partAt(question, Number(cursor.slice("after-".length)) + 1)

const explore = (rule: Rule) =>
  checkReachable<World, Step>({
    initial: {
      state: beginParts(firsts.a),
      question: "a",
      out: [],
      pressed: 0,
      turned: 0,
    },
    actions: ({ question, out, pressed, turned }) => [
      ...(pressed < 4 ? [{ do: "press" } as const] : []),
      ...(turned < 2
        ? [{ do: "turn", question: question === "a" ? "b" : "a" } as const]
        : []),
      ...out.flatMap((to): Step[] => [
        { do: "answer", to },
        { do: "refuse", to },
      ]),
    ],
    step: (world, step) => {
      if (step.do === "turn")
        return {
          ...world,
          question: step.question,
          turned: world.turned + 1,
          state: rule(world.state, { kind: "began", first: firsts[step.question] }),
        }
      if (step.do === "press") {
        const state = rule(world.state, { kind: "asked" })
        const isAsked = state.state === "waiting" && state !== world.state
        const { question, state: before } = world
        return {
          ...world,
          state,
          pressed: world.pressed + 1,
          out:
            isAsked && before.more
              ? [
                  ...world.out,
                  { id: world.pressed + 1, question, cursor: before.more.cursor },
                ]
              : world.out,
        }
      }
      const { to } = step
      const told = { first: firsts[to.question], cursor: to.cursor }
      return {
        ...world,
        out: world.out.filter(({ id }) => id !== to.id),
        state: rule(
          world.state,
          step.do === "answer"
            ? { kind: "answered", ...told, part: nextPart(to) }
            : { kind: "refused", ...told },
        ),
      }
    },
    invariants: [
      {
        name: "has each part once, in order, of the question shown",
        check: ({ state, question }) =>
          state.items.every((item, at) => item === `${question}${at}`),
      },
      {
        name: "says how much is left",
        check: ({ state }) => (state.more?.left ?? 0) === 3 - state.items.length,
      },
      {
        name: "waits only for a part that is still to come",
        check: ({ state, question, out }) =>
          state.state !== "waiting" ||
          out.some((to) => to.question === question && to.cursor === state.more?.cursor),
      },
    ],
  })

it("[CHATSCORE-002|property] adds each part once, to its own question, in every order", () => {
  const result = explore(stepParts)
  expect(result.violation).toBeUndefined()
  expect(result.truncated).toBe(false)
  expect(result.visited).toBeGreaterThan(200)
})

it("asks once for a second press", () => {
  const waiting = stepParts(beginParts(firsts.a), { kind: "asked" })
  expect(stepParts(waiting, { kind: "asked" })).toBe(waiting)
})

it.each<[string, Rule]>([
  [
    "adds a part of another question",
    (state, event) =>
      stepParts(
        state,
        event.kind === "answered" ? { ...event, first: state.first } : event,
      ),
  ],
  [
    "adds a part twice",
    (state, event) =>
      event.kind === "answered" && event.first === state.first
        ? {
            ...state,
            items: [...state.items, ...event.part.items],
            more: event.part.more,
          }
        : stepParts(state, event),
  ],
  [
    "keeps waiting after another question",
    (state, event) => {
      const next = stepParts(state, event)
      return event.kind === "began" ? { ...next, state: state.state } : next
    },
  ],
])("finds the fault in a rule that %s", (_, rule) => {
  expect(explore(rule).violation).toBeDefined()
})

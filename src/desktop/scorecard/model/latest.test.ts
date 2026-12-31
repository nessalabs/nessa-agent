import { expect, it } from "vitest"
import { checkReachable } from "../../model/check-reachable"
import { nothingAsked, stepLatest, type Latest, type LatestEvent } from "./latest"

type Out = { readonly ask: number; readonly question: string }
interface World {
  readonly state: Latest<Out>
  readonly out: readonly Out[]
  readonly asked: number
  readonly lastTold: Out | null
  readonly lastRefused: Out | null
}
type Rule = (state: Latest<Out>, event: LatestEvent<Out>) => Latest<Out>
type Step =
  | { readonly do: "ask"; readonly question: string }
  | { readonly do: "answer" | "refuse"; readonly to: Out }

const mostAsks = 4
const start: World = {
  state: nothingAsked,
  out: [],
  asked: 0,
  lastTold: null,
  lastRefused: null,
}

const explore = (rule: Rule) =>
  checkReachable<World, Step>({
    initial: start,
    actions: ({ out, asked }) => [
      ...(asked < mostAsks
        ? ["a", "b"].map((question): Step => ({ do: "ask", question }))
        : []),
      ...out.flatMap((to): Step[] => [
        { do: "answer", to },
        { do: "refuse", to },
      ]),
    ],
    step: (world, step) => {
      if (step.do === "ask") {
        const to = { ask: world.asked + 1, question: step.question }
        return {
          ...world,
          state: rule(world.state, { kind: "asked", ...to }),
          out: [...world.out, to],
          asked: to.ask,
        }
      }
      const { to } = step
      const isNewest = to.ask === world.asked
      const out = world.out.filter((each) => each.ask !== to.ask)
      return step.do === "answer"
        ? {
            ...world,
            out,
            state: rule(world.state, { kind: "answered", ask: to.ask, value: to }),
            lastTold: isNewest ? to : world.lastTold,
          }
        : {
            ...world,
            out,
            state: rule(world.state, {
              kind: "refused",
              ask: to.ask,
              why: "unanswered",
            }),
            lastTold:
              isNewest && world.lastTold?.question !== to.question
                ? null
                : world.lastTold,
            lastRefused: isNewest ? to : world.lastRefused,
          }
    },
    invariants: [
      {
        name: "shows what the newest answered question was told",
        check: ({ state, lastTold }) =>
          state.shown === null || state.shown.value.ask === lastTold?.ask,
      },
      {
        name: "stands under the question it answers",
        check: ({ state }) =>
          state.shown === null || state.shown.question === state.shown.value.question,
      },
      {
        name: "a refusal leaves no rows of another question",
        check: ({ state }) =>
          state.refused === null ||
          state.shown === null ||
          state.shown.question === state.question,
      },
      {
        name: "waits only for an answer that is still to come",
        check: ({ state, out, asked }) =>
          state.isWaiting === out.some(({ ask }) => ask === asked),
      },
      {
        name: "says a refusal of the newest question",
        check: ({ state, asked, lastRefused }) =>
          (state.refused !== null) === (asked > 0 && lastRefused?.ask === asked),
      },
      {
        name: "keeps the rows when the same question is refused again",
        check: ({ state, lastTold }) =>
          state.refused === null ||
          lastTold?.question !== state.question ||
          state.shown !== null,
      },
    ],
  })

it("[CHATSCORE-001|property] shows the answer to the newest question in every order", () => {
  const result = explore(stepLatest)
  expect(result.violation).toBeUndefined()
  expect(result.truncated).toBe(false)
  expect(result.visited).toBeGreaterThan(200)
})

it.each<[string, Rule]>([
  [
    "takes a late answer",
    (state, event) =>
      stepLatest(
        state,
        event.kind === "answered" && state.isWaiting
          ? { ...event, ask: state.ask }
          : event,
      ),
  ],
  [
    "keeps the old rows under a refused question",
    (state, event) => {
      const next = stepLatest(state, event)
      return event.kind === "refused" ? { ...next, shown: state.shown } : next
    },
  ],
  [
    "stops waiting on a late refusal",
    (state, event) =>
      event.kind === "refused"
        ? { ...stepLatest(state, event), isWaiting: false }
        : stepLatest(state, event),
  ],
])("finds the fault in a rule that %s", (_, rule) => {
  expect(explore(rule).violation).toBeDefined()
})

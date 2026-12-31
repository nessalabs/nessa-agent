import { expect, it } from "vitest"
import { checkReachable } from "../../model/check-reachable"
import type { Refusal } from "./latest"
import { notSending, reopened, requestIdFor, stepSend, type Sending } from "./send"

interface Out {
  readonly requestId: string
  readonly content: string
}
interface World {
  readonly state: Sending
  readonly out: readonly Out[]
  readonly started: readonly Out[]
  readonly ids: number
  readonly lost: Readonly<Record<string, string>>
}
type Step =
  | { readonly do: "open" | "cancel" | "reopen" }
  | { readonly do: "send"; readonly content: string }
  | { readonly do: "answer" | "lose" | "deny"; readonly to: Out }

const chatsFor = (started: readonly Out[], content: string) =>
  new Set(
    started.filter((each) => each.content === content).map((each) => each.requestId),
  ).size

const explore = (rule: typeof stepSend) =>
  checkReachable<World, Step>({
    initial: { state: notSending, out: [], started: [], ids: 0, lost: {} },
    actions: ({ out, ids }) => [
      { do: "open" },
      { do: "cancel" },
      { do: "reopen" },
      ...(ids < 4 ? ["a", "b"].map((content) => ({ do: "send", content }) as const) : []),
      ...out.flatMap((to): Step[] => [
        { do: "answer", to },
        { do: "lose", to },
        { do: "deny", to },
      ]),
    ],
    step: (world, step) => {
      if (step.do === "open")
        return { ...world, state: rule(world.state, { kind: "opened" }) }
      if (step.do === "reopen")
        return {
          ...world,
          state: reopened(world.state.unanswered),
          out: [],
          started: [...world.started, ...world.out],
          lost: world.out.reduce(
            (lost, { content, requestId }) => ({ ...lost, [content]: requestId }),
            world.lost,
          ),
        }
      if (step.do === "send") {
        if (world.state.state !== "writing") return world
        const { content } = step
        const requestId = requestIdFor(world.state, content, `r${world.ids}`)
        return {
          ...world,
          ids: world.ids + 1,
          state: rule(world.state, { kind: "sent", content, newId: requestId }),
          out: [...world.out, { requestId, content }],
        }
      }
      if (!("to" in step))
        return { ...world, state: rule(world.state, { kind: "cancelled" }) }
      const { to } = step
      const out = world.out.filter((each) => each !== to)
      const why: Refusal = step.do === "deny" ? "denied" : "unanswered"
      const { [to.content]: _, ...rest } = world.lost
      return {
        ...world,
        out,
        lost: step.do === "lose" ? { ...rest, [to.content]: to.requestId } : rest,
        started: step.do === "deny" ? world.started : [...world.started, to],
        state: rule(
          world.state,
          step.do === "answer"
            ? { kind: "started", requestId: to.requestId }
            : { kind: "refused", requestId: to.requestId, why },
        ),
      }
    },
    key: (world) =>
      JSON.stringify({
        ...world,
        state: { ...world.state, unanswered: [...world.state.unanswered] },
      }),
    invariants: [
      { name: "one send is out at most", check: ({ out }) => out.length <= 1 },
      {
        name: "a lost answer keeps its request for the same content",
        check: ({ state, started }) =>
          state.refused !== "unanswered" ||
          state.unanswered.get(started.at(-1)?.content ?? "") ===
            started.at(-1)?.requestId,
      },
      {
        name: "every lost answer keeps its request until it is answered",
        check: ({ state, lost }) =>
          Object.entries(lost).every(
            ([content, id]) => state.unanswered.get(content) === id,
          ),
      },
      {
        name: "while a send is out, its form can’t be left",
        check: ({ state, out }) => out.length === 0 || state.state === "sending",
      },
    ],
  })

it("[CHATSCORE-009|property] never has two sends out, and tries a lost one again as the same request", () => {
  const result = explore(stepSend)
  expect(result.violation).toBeUndefined()
  expect(result.truncated).toBe(false)
  expect(result.visited).toBeGreaterThan(50)
})

it("starts one chat however often a lost answer is tried again", () => {
  let state = stepSend(notSending, { kind: "opened" })
  const started: Out[] = []
  for (const newId of ["r1", "r2", "r3"]) {
    const requestId = requestIdFor(state, "a", newId)
    state = stepSend(state, { kind: "sent", content: "a", newId })
    started.push({ requestId, content: "a" })
    state = stepSend(state, { kind: "refused", requestId, why: "unanswered" })
    state = stepSend(state, { kind: "cancelled" })
    state = stepSend(state, { kind: "opened" })
  }
  expect(chatsFor(started, "a")).toBe(1)
})

it("notices a rule that lets the form be left while it is out", () => {
  const broken: typeof stepSend = (now, event) =>
    event.kind === "cancelled" ? { ...now, state: "closed" } : stepSend(now, event)
  expect(explore(broken).violation).toBeDefined()
})

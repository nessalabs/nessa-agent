import { expect, it } from "vitest"
import type { Decision } from "./decisions"
import {
  readAnswered,
  readAsked,
  readFailed,
  type DecisionReadState,
  type HeldDecisions,
} from "./decision-reads"

type Outcome = "pending" | "answered" | "failed"

interface World {
  readonly held: HeldDecisions | undefined
  readonly outcomes: readonly Outcome[]
  readonly lists: readonly (readonly Decision[])[]
}

const listOf = (read: number) =>
  [{ ask: { askId: `read-${read}` } }] as unknown as Decision[]

function steps(world: World, reads: number): World[] {
  const next: World[] = []
  if (world.outcomes.length < reads) {
    const read = world.outcomes.length + 1
    next.push({
      held: readAsked(world.held, read),
      outcomes: [...world.outcomes, "pending"],
      lists: [...world.lists, listOf(read)],
    })
  }
  world.outcomes.forEach((outcome, at) => {
    if (outcome !== "pending" || !world.held) return
    const read = at + 1
    const settled = (to: Outcome) => world.outcomes.map((one, i) => (i === at ? to : one))
    next.push({
      ...world,
      held: readAnswered(world.held, read, world.lists[at]),
      outcomes: settled("answered"),
    })
    next.push({
      ...world,
      held: readFailed(world.held, read),
      outcomes: settled("failed"),
    })
  })
  return next
}

const stateOf: Record<Outcome, DecisionReadState> = {
  pending: "reading",
  answered: "read",
  failed: "failed",
}

function check(world: World) {
  if (!world.held) return
  const newestAnswered = world.outcomes.lastIndexOf("answered")
  expect(world.held.decisions).toBe(
    newestAnswered < 0 ? undefined : world.lists[newestAnswered],
  )
  expect(world.held.state).toBe(stateOf[world.outcomes.at(-1) ?? "pending"])
}

it("[MODEL-080|test|answer-delivery] shows the newest answered read and the newest asked read's state in every order of up to four reads", () => {
  const reads = 4
  let worlds: World[] = [{ held: undefined, outcomes: [], lists: [] }]
  let seen = 0
  while (worlds.length) {
    worlds = worlds.flatMap((world) => steps(world, reads))
    worlds.forEach(check)
    seen += worlds.length
  }
  expect(seen).toBeGreaterThan(1000)
})

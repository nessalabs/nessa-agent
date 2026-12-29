import { expect, it } from "vitest"
import { checkReachable } from "../../desktop/model/check-reachable"
import {
  answerable,
  coveredByAll,
  deskAfter,
  deskListing,
  emptyDesk,
  turnedDownByWords,
  type AskDesk,
} from "./panel-asks"

interface World {
  readonly desk: AskDesk
  readonly listed: readonly string[]
  readonly asked: readonly string[]
  readonly seen: readonly string[]
  readonly offered: readonly string[]
  readonly settling?: string
}

const every = ["a", "b", "c"]

const withDesk = (world: World, desk: AskDesk): World => {
  const moved = desk.front !== world.desk.front
  return {
    ...world,
    desk,
    ...(moved ? { settling: desk.front } : {}),
    offered: desk.covers ?? [],
  }
}

const listing = (world: World, listed: readonly string[]): World =>
  withDesk({ ...world, listed }, deskListing(world.desk, listed))

function step(world: World, action: string): World | undefined {
  const [kind, key] = action.split(":") as [string, string | undefined]
  switch (kind) {
    case "ask":
      return world.asked.includes(key!)
        ? undefined
        : listing({ ...world, asked: [...world.asked, key!] }, [...world.listed, key!])
    case "end":
      return world.listed.includes(key!)
        ? listing(
            world,
            world.listed.filter((each) => each !== key),
          )
        : undefined
    case "drawn":
      return world.desk.front === undefined || world.desk.settled
        ? undefined
        : {
            ...withDesk(
              world,
              deskAfter(world.desk, { kind: "settled", key: world.desk.front }),
            ),
            seen: [...new Set([...world.seen, world.desk.front])].sort(),
          }
    case "late":
      return withDesk(world, deskAfter(world.desk, { kind: "settled", key: key! }))
    case "hidden":
      return withDesk(world, deskAfter(world.desk, { kind: "hidden" }))
    case "choices":
      return withDesk(
        world,
        deskAfter(world.desk, { kind: "choices", listed: world.listed }),
      )
    case "details":
      return withDesk(world, deskAfter(world.desk, { kind: "details" }))
  }
  return undefined
}

const explored = (sync = deskListing) =>
  checkReachable<World>({
    initial: { desk: emptyDesk, listed: [], asked: [], seen: [], offered: [] },
    actions: (world) => [
      ...every.map((key) => `ask:${key}`),
      ...every.map((key) => `end:${key}`),
      ...every.filter((key) => key !== world.desk.front).map((key) => `late:${key}`),
      "drawn",
      "hidden",
      "choices",
      "details",
    ],
    step: (world, action) => {
      const next = step(world, action)
      return next && sync !== deskListing
        ? { ...next, desk: sync(next.desk, next.listed) }
        : next
    },
    maxStates: 50_000,
    invariants: [
      {
        name: "the front question is always one that waits",
        check: ({ desk, listed }) =>
          desk.front === undefined ? listed.length === 0 : listed.includes(desk.front),
      },
      {
        name: "a press answers only a question that was drawn long enough",
        check: ({ desk, seen }) => {
          const key = answerable(desk)
          return key === undefined || seen.includes(key)
        },
      },
      {
        name: "Allow all covers only what its list named",
        check: ({ desk, listed, offered }) =>
          coveredByAll(desk, listed).every(
            (key) => offered.includes(key) && listed.includes(key),
          ),
      },
      {
        name: "words turn down every waiting question or none",
        check: ({ desk, listed }) => {
          const down = turnedDownByWords(desk, listed)
          return desk.settled ? down.length === listed.length : down.length === 0
        },
      },
    ],
  })

it("[PANELASK-001|test|every-order-of-questions] holds its rules in every order", () => {
  const result = explored()
  expect(result.violation).toBeUndefined()
  expect(result.truncated).toBe(false)
  expect(result.visited).toBeGreaterThan(200)
})

it("[PANELASK-001|test|front-keeps-its-place] a new question never takes the front", () => {
  const first = deskAfter(deskListing(emptyDesk, ["a"]), { kind: "settled", key: "a" })
  expect(deskListing(first, ["b", "a"])).toBe(first)
})

it("[PANELASK-002|test|next-question-waits-again] the next question settles again", () => {
  const first = deskAfter(deskListing(emptyDesk, ["a", "b"]), {
    kind: "settled",
    key: "a",
  })
  expect(answerable(first)).toBe("a")
  const next = deskListing(first, ["b"])
  expect(next.front).toBe("b")
  expect(answerable(next)).toBeUndefined()
  expect(answerable(deskAfter(next, { kind: "settled", key: "a" }))).toBeUndefined()
})

it("[PANELASK-002|test|late-questions-are-not-covered] Allow all leaves out a question that came later", () => {
  const ready = deskAfter(deskListing(emptyDesk, ["a", "b"]), {
    kind: "settled",
    key: "a",
  })
  const open = deskAfter(ready, { kind: "choices", listed: ["a", "b"] })
  expect(coveredByAll(open, ["a", "b", "c"])).toEqual(["a", "b"])
  expect(coveredByAll(open, ["b", "c"])).toEqual(["b"])
  expect(coveredByAll(ready, ["a", "b"])).toEqual([])
})

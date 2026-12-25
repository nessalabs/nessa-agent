import { expect, it } from "vitest"
import { checkReachable } from "../../model/check-reachable"
import { noReads, stepReads, type PageReads, type PageReadsEvent } from "./page-reads"

type World = { reads: PageReads; unseen: boolean; clockOwed: boolean }

const events: PageReadsEvent[] = [
  { kind: "asked", cause: "clock" },
  { kind: "asked", cause: "page" },
  { kind: "answered" },
]

function step(world: World, event: PageReadsEvent): World {
  if (event.kind === "answered" && world.reads.running === null) return world
  const reads = stepReads(world.reads, event)
  const began = event.kind === "answered" || world.reads.running === null
  return {
    reads,
    unseen: event.kind === "asked" && !began,
    clockOwed:
      !began && (world.clockOwed || (event.kind === "asked" && event.cause === "clock")),
  }
}

it("[BROWSERTINT-006|unit|reads] every ask is answered by a read that began after it, one read at a time", () => {
  const checked = checkReachable<World, PageReadsEvent>({
    initial: { reads: noReads, unseen: false, clockOwed: false },
    actions: events,
    step,
    invariants: [
      {
        name: "an ask that came during a read has another read coming",
        check: ({ reads, unseen }) => !unseen || reads.next !== null,
      },
      {
        name: "nothing waits while no read runs",
        check: ({ reads }) => reads.running !== null || reads.next === null,
      },
      {
        name: "the clock's ask is not lost to the page's",
        check: ({ reads, clockOwed }) => !clockOwed || reads.next === "clock",
      },
    ],
  })
  expect(checked.violation).toBeUndefined()
  expect(checked.truncated).toBe(false)
  expect(checked.visited).toBeGreaterThanOrEqual(7)
})

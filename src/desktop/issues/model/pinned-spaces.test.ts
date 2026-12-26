import { describe, expect, it } from "vitest"
import { noPinnedSpaces, pinnedFirst, pinSpace, type PinnedSpaces } from "./pinned-spaces"

const names = ["a", "b", "c"]
const sets = names.reduce<string[][]>(
  (all, name) => [...all, ...all.map((each) => [...each, name])],
  [[]],
)

describe("[BROWSERMARK-007] pinned rows", () => {
  it("holds each open row once and nothing closed, from every reachable state", () => {
    const seen = new Map<string, PinnedSpaces>([["", noPinnedSpaces]])
    const queue: PinnedSpaces[] = [noPinnedSpaces]
    for (const pins of queue)
      for (const open of sets)
        for (const space of names)
          for (const pinned of [true, false]) {
            const next = pinSpace(pins, open, space, pinned)
            expect(new Set(next).size).toBe(next.length)
            expect(next.every((each) => open.includes(each))).toBe(true)
            expect(next.includes(space)).toBe(pinned && open.includes(space))
            for (const other of open)
              if (other !== space) expect(next.includes(other)).toBe(pins.includes(other))
            const rows = pinnedFirst(open, next)
            expect([...rows].sort()).toEqual([...open].sort())
            expect(rows.slice(0, next.length).every((each) => next.includes(each))).toBe(
              true,
            )
            if (!seen.has(next.join())) {
              seen.set(next.join(), next)
              queue.push(next)
            }
          }
    expect(seen.size).toBe(16)
  })

  it("leaves the order alone when nothing is pinned", () => {
    expect(pinnedFirst(names, noPinnedSpaces)).toBe(names)
  })
})

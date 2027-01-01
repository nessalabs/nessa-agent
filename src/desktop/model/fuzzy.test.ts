import { describe, expect, it } from "vitest"
import { fuzzy } from "./fuzzy"

describe("fuzzy matching", () => {
  it("matches characters in order, and nothing else", () => {
    expect(fuzzy("rtb", "Retry budget")?.hits).toEqual([0, 2, 6])
    expect(fuzzy("zz", "Retry budget")).toBeNull()
  })

  it("matches everything, with nothing highlighted, for an empty query", () => {
    expect(fuzzy("  ", "anything")).toEqual({ score: 0, hits: [] })
  })

  it("scores runs and word starts above scattered letters", () => {
    const run = fuzzy("bud", "Retry budget")!
    const scattered = fuzzy("bud", "abundant duty")!
    expect(run.score).toBeGreaterThan(scattered.score)
  })
})

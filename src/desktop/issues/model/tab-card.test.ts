import { describe, expect, it } from "vitest"
import { noCard, shownTab, stepCard, type TabCard, type TabCardEvent } from "./tab-card"

const tabs = ["a", "b"] as const
const fronts = ["lead", "a", "b"] as const

const events: readonly TabCardEvent[] = [
  ...tabs.flatMap((tab) =>
    fronts.map((front) => ({ kind: "enter", tab, front }) as const),
  ),
  ...tabs.map((tab) => ({ kind: "elapse", tab }) as const),
  { kind: "leave" },
  { kind: "cool" },
  { kind: "select" },
  ...tabs.map((tab) => ({ kind: "gone", tab }) as const),
]

function mulberry32(seed: number) {
  return () => {
    seed |= 0
    seed = (seed + 0x6d2b79f5) | 0
    let t = Math.imul(seed ^ (seed >>> 15), 1 | seed)
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

describe("a browser tab's card", () => {
  it("over random runs: shown only for the tab it waited on, never for the front, gone with its tab", () => {
    for (let seed = 1; seed <= 400; seed++) {
      const random = mulberry32(seed)
      let card: TabCard = noCard
      for (let step = 0; step < 60; step++) {
        const event = events[Math.floor(random() * events.length)]
        const next = stepCard(card, event)
        if (event.kind === "enter" && event.tab === event.front)
          expect(next.kind).toBe("idle")
        if (event.kind === "select" || event.kind === "leave")
          expect(next.kind).toBe("idle")
        if (event.kind === "gone" && next.kind !== "idle")
          expect(next.tab).not.toBe(event.tab)
        if (next.kind === "shown" && card.kind !== "shown") {
          const instant = event.kind === "enter" && card.warm
          const waited =
            event.kind === "elapse" && card.kind === "wait" && card.tab === next.tab
          expect(instant || waited).toBe(true)
        }
        if (event.kind === "elapse" && card.kind === "wait" && card.tab !== event.tab)
          expect(next).toBe(card)
        card = next
      }
    }
  })

  it("opens at once after another card, and waits again once it has cooled", () => {
    let card = stepCard(noCard, { kind: "enter", tab: "a", front: "lead" })
    expect(card).toEqual({ kind: "wait", tab: "a", warm: false })
    card = stepCard(card, { kind: "elapse", tab: "a" })
    expect(card).toEqual({ kind: "shown", tab: "a", warm: true })
    card = stepCard(card, { kind: "leave" })
    card = stepCard(card, { kind: "enter", tab: "b", front: "lead" })
    expect(card).toEqual({ kind: "shown", tab: "b", warm: true })
    card = stepCard(stepCard(card, { kind: "leave" }), { kind: "cool" })
    expect(stepCard(card, { kind: "enter", tab: "a", front: "lead" }).kind).toBe("wait")
  })

  it("never names the front tab or a closed one as shown", () => {
    const card: TabCard = { kind: "shown", tab: "a", warm: true }
    expect(shownTab(card, "a", new Set(["a", "b"]))).toBeNull()
    expect(shownTab(card, "lead", new Set(["b"]))).toBeNull()
    expect(shownTab(card, "lead", new Set(["a"]))).toBe("a")
  })
})

import { expect, it } from "vitest"
import { checkReachable } from "../../model/check-reachable"
import {
  firstFlight,
  pageMayDraw,
  stepFlight,
  type LinkFlight,
  type LinkFlightEvent,
} from "./link-flight"

const events: readonly LinkFlightEvent[] = [
  { kind: "landed" },
  { kind: "closeAsked", flies: true },
  { kind: "closeAsked", flies: false },
  { kind: "covered" },
  { kind: "uncovered" },
]

interface World {
  readonly flight: LinkFlight
  readonly drawn: boolean
  readonly covered: boolean
  readonly asks: number
}

it("[LINKPOP-008|unit|every-state] never flies with the live page drawn, and always ends once closing is asked", () => {
  for (const flies of [true, false]) {
    const answer = checkReachable<World, LinkFlightEvent>({
      initial: { flight: firstFlight(flies), drawn: !flies, covered: false, asks: 0 },
      actions: events,
      step: ({ flight, drawn, covered, asks }, event) => {
        const next = stepFlight(flight, event)
        const hides = flight.kind === "leaving" && event.kind === "covered"
        return {
          flight: next,
          drawn: !hides && (drawn || pageMayDraw(next)),
          covered: covered || hides,
          asks: Math.min(2, asks + (event.kind === "closeAsked" ? 1 : 0)),
        }
      },
      invariants: [
        {
          name: "nothing flies under a drawn page",
          check: ({ flight, drawn }) =>
            !drawn ||
            (flight.kind !== "opening" && !(flight.kind === "gone" && flight.flies)),
        },
        {
          name: "a second ask closes at once",
          check: ({ flight, asks }) => asks < 2 || flight.kind === "gone",
        },
        {
          name: "nothing closes unasked",
          check: ({ flight, asks }) =>
            asks > 0 || flight.kind === "opening" || flight.kind === "open",
        },
        {
          name: "a wait for the page always has an answer that ends it",
          check: ({ flight }) =>
            flight.kind !== "leaving" ||
            (["covered", "uncovered"] as const).every(
              (kind) => stepFlight(flight, { kind }).kind === "gone",
            ),
        },
      ],
    })
    expect(answer).toMatchObject({ ok: true, truncated: false })
    expect(answer.visited).toBeGreaterThan(5)
  }
})

it("[LINKPOP-008|unit|closed-is-final] a late answer after closing changes nothing", () => {
  for (const flies of [true, false]) {
    const gone: LinkFlight = { kind: "gone", flies }
    for (const event of events) expect(stepFlight(gone, event)).toBe(gone)
  }
})

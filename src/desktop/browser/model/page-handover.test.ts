import { expect, it } from "vitest"
import { checkReachable } from "../../model/check-reachable"
import {
  noHandover,
  stepHandover,
  type Handover,
  type HandoverEvent,
} from "./page-handover"

type Place = "shown" | "held" | "given" | "closed"

interface World {
  readonly handover: Handover<string>
  readonly pages: Readonly<Record<string, Place>>
  readonly given: string | null
  readonly twice: boolean
}

const pages = ["p1", "p2"]
const takers = ["tab", "panel"]

function events(world: World): readonly HandoverEvent<string>[] {
  return [
    ...takers.map((to) => ({ kind: "offered", to }) as const),
    { kind: "withdrawn" },
    ...pages
      .filter((page) => world.pages[page] === "shown")
      .map((page) => ({ kind: "released", page }) as const),
    ...takers.map((by) => ({ kind: "claimed", by }) as const),
    ...pages.map((page) => ({ kind: "lapsed", page }) as const),
  ]
}

function play(world: World, event: HandoverEvent<string>): World {
  const { next, close, give } = stepHandover(world.handover, event)
  const places = { ...world.pages }
  if (event.kind === "released") places[event.page] = "held"
  const twice = [close, give].some(
    (page) => page !== null && (places[page] === "given" || places[page] === "closed"),
  )
  if (close !== null) places[close] = "closed"
  if (give !== null) places[give] = "given"
  return {
    handover: next,
    pages: places,
    given: give !== null && event.kind === "claimed" ? event.by : null,
    twice: world.twice || twice || (close !== null && close === give),
  }
}

it("[LINKPOP-004|unit|every-state] gives or closes every page once and loses none", () => {
  const answer = checkReachable<World, HandoverEvent<string>>({
    initial: {
      handover: noHandover,
      pages: { p1: "shown", p2: "shown" },
      given: null,
      twice: false,
    },
    actions: events,
    step: play,
    invariants: [
      { name: "never both given and closed", check: ({ twice }) => !twice },
      {
        name: "a page out of view is held by the handover",
        check: ({ handover, pages: places }) =>
          Object.entries(places).every(
            ([page, place]) =>
              (place === "held") === (handover.kind === "held" && handover.page === page),
          ),
      },
    ],
  })
  expect(answer).toMatchObject({ ok: true, truncated: false })
  expect(answer.visited).toBeGreaterThan(20)
})

it("[LINKPOP-004|unit|named-taker] gives the page only to the tab it was offered to", () => {
  const held = stepHandover(
    stepHandover(noHandover, { kind: "offered", to: "tab" }).next,
    {
      kind: "released",
      page: "p1",
    },
  ).next
  expect(stepHandover(held, { kind: "claimed", by: "panel" })).toEqual({
    next: held,
    close: null,
    give: null,
  })
  expect(stepHandover(held, { kind: "claimed", by: "tab" })).toEqual({
    next: noHandover,
    close: null,
    give: "p1",
  })
})

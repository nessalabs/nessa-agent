import { describe, expect, it } from "vitest"
import { checkReachable } from "../../model/check-reachable"
import { inkContrast, inkOn } from "../../../contrast"
import {
  heldReads,
  noTint,
  quietContrast,
  quietInk,
  stepTint,
  type PageTint,
  type PageTintEvent,
} from "./page-tint"

type World = {
  tint: PageTint
  known: Record<string, string>
  silent: number
  last: string
}

const urls = ["https://a.test/", "https://b.test/"]
const colors = ["#ffffff", "#0d1117", null, "red"]
const events: PageTintEvent[] = [
  { kind: "gone" },
  ...urls.flatMap((url) =>
    colors.flatMap((color) =>
      (["clock", "page"] as const).map((cause): PageTintEvent => ({
        kind: "read",
        url,
        color,
        cause,
      })),
    ),
  ),
]
const valid = (color: string | null) => color !== null && inkOn(color) !== null

function step(world: World, event: PageTintEvent): World {
  const tint = stepTint(world.tint, event)
  if (event.kind === "gone") return { tint, known: {}, silent: 0, last: "" }
  const answered = valid(event.color)
  const own = answered || (world.tint.kind === "tinted" && world.tint.from === event.url)
  return {
    tint,
    known: answered
      ? { ...world.known, [event.url]: event.color as string }
      : world.known,
    silent: own
      ? 0
      : Math.min(world.silent + (event.cause === "clock" ? 1 : 0), heldReads),
    last: event.url,
  }
}

describe("BROWSERTINT-001 the header's colour", () => {
  it("holds in every order of reads, silences and closes", () => {
    const checked = checkReachable<World, PageTintEvent>({
      initial: { tint: noTint, known: {}, silent: 0, last: "" },
      actions: events,
      step,
      invariants: [
        {
          name: "a colour is one its page reported last",
          check: ({ tint, known }) =>
            tint.kind === "none" || known[tint.from] === tint.color,
        },
        {
          name: "another page's colour is never kept past the hold",
          check: ({ tint, last, silent }) =>
            tint.kind === "none" || tint.from === last || silent < heldReads,
        },
        {
          name: "an answered read shows at once",
          check: ({ tint }, path) => {
            const event = path.at(-1)
            return (
              event?.kind !== "read" ||
              !valid(event.color) ||
              (tint.kind === "tinted" &&
                tint.color === event.color &&
                tint.from === event.url)
            )
          },
        },
        {
          name: "a page that is gone leaves no colour",
          check: ({ tint }, path) => path.at(-1)?.kind !== "gone" || tint.kind === "none",
        },
      ],
    })
    expect(checked.violation).toBeUndefined()
    expect(checked.truncated).toBe(false)
    expect(checked.visited).toBeGreaterThan(20)
  })

  it("keeps the last colour however often a silent page asks to be read", () => {
    const shown = stepTint(noTint, {
      kind: "read",
      url: urls[0]!,
      color: "#ffffff",
      cause: "clock",
    })
    const silent = { kind: "read", url: urls[1]!, color: null } as const
    let tint = shown
    for (let at = 0; at < heldReads * 2; at += 1)
      tint = stepTint(tint, { ...silent, cause: "page" })
    expect(tint).toBe(shown)
    for (let at = 0; at < heldReads; at += 1)
      tint = stepTint(tint, { ...silent, cause: "clock" })
    expect(tint).toBe(noTint)
  })

  it("keeps the same state when nothing changed", () => {
    const read: PageTintEvent = {
      kind: "read",
      url: urls[0]!,
      color: "#ffffff",
      cause: "clock",
    }
    const once = stepTint(noTint, read)
    expect(stepTint(once, read)).toBe(once)
    expect(stepTint(once, { ...read, color: null })).toBe(once)
  })
})

describe("BROWSERTINT-002 the header's ink", () => {
  it("reads at 4.5:1 or better on every colour", () => {
    const steps = Array.from({ length: 18 }, (_, at) => at * 15)
    const part = (value: number) => value.toString(16).padStart(2, "0")
    let worst = Infinity
    for (const red of steps)
      for (const green of steps)
        for (const blue of steps) {
          const color = `#${part(red)}${part(green)}${part(blue)}`
          worst = Math.min(worst, inkContrast(color, inkOn(color)!)!)
        }
    expect(worst).toBeGreaterThanOrEqual(4.5)
  })

  it("dims quieter text only where it still reads at 4.5:1", () => {
    for (const color of ["#0d1117", "#ffffff", "#24292f"])
      expect(quietInk(color, inkOn(color)!)).toBe("dimmed")
    for (const color of ["#1a73e8", "#777777"])
      expect(quietInk(color, inkOn(color)!)).toBe("full")
    expect(quietContrast("#ffffff", "dark")).toBeGreaterThanOrEqual(4.5)
    expect(quietContrast("#1a73e8", "dark")).toBeLessThan(4.5)
  })

  it("is light on dark pages and dark on light ones", () => {
    expect(inkOn("#0d1117")).toBe("light")
    expect(inkOn("#ffffff")).toBe("dark")
    expect(inkOn("rgb(0,0,0)")).toBeNull()
  })
})

import { describe, expect, it } from "vitest"
import {
  answered,
  asked,
  dueNow,
  nothingKnown,
  phaseOf,
  pictured,
  refused,
  shownReminders,
  type ReminderChanges,
  type ReminderPicture,
} from "./reminders"

interface World {
  readonly window: ReminderChanges
  readonly kept: ReminderPicture
  readonly asks: number
  readonly sent: readonly { readonly id: string; readonly until: number | null }[]
  readonly answers: readonly { readonly id: string; readonly revision: number }[]
  readonly pictures: readonly ReminderPicture[]
}

const G = "home"
const sameId = (_: string, rawId: string) => rawId
const shown = (window: ReminderChanges) =>
  shownReminders(window, sameId, () => ({ gatewayId: "home" })).get("a")

const start: World = {
  window: pictured(nothingKnown, G, { revision: 0, items: new Map() }),
  kept: { revision: 0, items: new Map() },
  asks: 0,
  sent: [],
  answers: [],
  pictures: [],
}

function next(world: World): World[] {
  const { window, kept, sent, answers, pictures } = world
  const after: World[] = []
  if (world.asks < 3)
    for (const until of [10, null]) {
      const id = String(world.asks)
      const change =
        until === null ? ({ kind: "clear" } as const) : ({ kind: "set", until } as const)
      const asks = asked(window, { requestId: id, gatewayId: G, rawId: "a", change })
      expect(shown(asks)).toBe(until ?? undefined)
      after.push({
        ...world,
        window: asks,
        asks: world.asks + 1,
        sent: [...sent, { id, until }],
      })
    }
  const [first, ...later] = sent
  if (first) {
    const items = new Map(kept.items)
    if (first.until === null) items.delete("a")
    else items.set("a", first.until)
    const changed = first.until !== null || kept.items.has("a")
    const now = changed ? { revision: kept.revision + 1, items } : kept
    after.push({
      ...world,
      kept: now,
      sent: later,
      answers: [...answers, { id: first.id, revision: now.revision }],
      pictures: changed ? [...pictures, now] : pictures,
    })
    after.push({ ...world, sent: later, window: refused(window, first.id) })
  }
  const [answer, ...unheard] = answers
  if (answer)
    after.push({
      ...world,
      answers: unheard,
      window: answered(window, answer.id, answer.revision),
    })
  const [picture, ...unseen] = pictures
  if (picture)
    after.push({ ...world, pictures: unseen, window: pictured(window, G, picture) })
  return after
}

const keyOf = (world: World) =>
  JSON.stringify(world, (_, value: unknown) =>
    value instanceof Map ? [...value] : value,
  )

describe("a person's reminders in the window", () => {
  it("[CHATREMIND-002|test|every-order-ends-at-what-is-kept] shows the newest ask, and what the gateway keeps once all is heard", () => {
    const seen = new Map([[keyOf(start), start]])
    const open = [start]
    let settled = 0
    for (let world = open.pop(); world; world = open.pop()) {
      if (!world.sent.length && !world.answers.length && !world.pictures.length) {
        settled += 1
        expect(shown(world.window)).toBe(world.kept.items.get("a"))
        expect(world.window.waiting).toEqual([])
      }
      for (const each of next(world)) {
        if (seen.has(keyOf(each))) continue
        seen.set(keyOf(each), each)
        open.push(each)
      }
    }
    expect(settled).toBeGreaterThan(10)
  })

  it("[CHATREMIND-002|test|late-picture-changes-nothing] keeps an answered change until a picture holds it", () => {
    const change = { kind: "set", until: 10 } as const
    let window = asked(start.window, { requestId: "1", gatewayId: G, rawId: "a", change })
    window = answered(window, "1", 5)
    window = pictured(window, G, { revision: 4, items: new Map() })
    expect(shown(window)).toBe(10)
    window = pictured(window, G, { revision: 6, items: new Map() })
    expect(shown(window)).toBeUndefined()
  })

  it("forgets a gateway that may not be followed, with what was out there", () => {
    const change = { kind: "set", until: 10 } as const
    const out = asked(start.window, { requestId: "1", gatewayId: G, rawId: "a", change })
    expect(pictured(out, G, null)).toEqual(nothingKnown)
  })

  it("[CHATREMIND-001|test|due-from-its-time-on] is due from its time on, and never without one", () => {
    const reminders = new Map([
      ["a", 10],
      ["b", null],
    ])
    expect(phaseOf(reminders, "a", 9)).toBe("aside")
    expect(phaseOf(reminders, "a", 10)).toBe("due")
    expect(phaseOf(reminders, "b", 1e15)).toBe("aside")
    expect(phaseOf(reminders, "c", 10)).toBe("none")
    expect(dueNow(reminders, 10)).toEqual(["a"])
  })
})

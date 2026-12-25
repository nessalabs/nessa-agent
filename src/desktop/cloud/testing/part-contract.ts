import { describe, expect, it } from "vitest"
import type { CloudPart } from "../application/ports"
import { mayHaveHappened, refusalOf, type CloudRefusal } from "../model/refusal"

export type TestWeather =
  | { readonly kind: "fine" }
  | { readonly kind: "slow" }
  | { readonly kind: "offline" }
  | { readonly kind: "absent" }
  | { readonly kind: "malformed" }
  | { readonly kind: "lost" }
  | { readonly kind: "outage" }
  | { readonly kind: "refused"; readonly refusal: CloudRefusal }

export interface PartWorld<Change> {
  readonly part: CloudPart<Change>
  readonly read: () => Promise<unknown>
  readonly change: Change
  readonly other: Change
  readonly setWeather: (weather: TestWeather) => void
  readonly passTime: () => void
  readonly changeElsewhere: () => Promise<void>
  readonly refused?: CloudRefusal
}

export async function refusalFrom(run: Promise<unknown>): Promise<CloudRefusal> {
  try {
    await run
  } catch (error) {
    return refusalOf(error)
  }
  throw new Error("It was not refused")
}

async function turns(): Promise<void> {
  for (let turn = 0; turn < 50; turn += 1) await Promise.resolve()
}

const timeUsedUp: CloudRefusal = {
  kind: "limit_reached",
  limit: "live_seconds_per_month",
  most: 3,
}

const met: readonly (readonly [
  "offline" | "absent" | "refused",
  (refused: CloudRefusal) => CloudRefusal,
])[] = [
  ["offline", () => ({ kind: "offline" })],
  ["absent", () => ({ kind: "not_available" })],
  ["refused", (refused) => refused],
]

export function partContract<Change>(name: string, make: () => PartWorld<Change>) {
  describe(`${name} keeps what every part promises`, () => {
    it("[CLOUDUI-001|test|same-press-again] a press sent again with its id is done once", async () => {
      const { part, read, change } = make()
      await part.change("press-1", change)
      const once = await read()
      await part.change("press-1", change)
      expect(await read()).toEqual(once)
    })

    it("[CLOUDUI-001|test|id-used-twice] one id carries one change", async () => {
      const { part, read, change, other } = make()
      await part.change("press-1", change)
      const once = await read()
      const refusal = await refusalFrom(part.change("press-1", other))
      expect(mayHaveHappened(refusal)).toBe(false)
      expect(await read()).toEqual(once)
    })

    it.each([
      ["lost", "unanswered"],
      ["outage", "unavailable"],
    ] as const)(
      "[CLOUDUI-001|test|lost-answer] a change met by %s may have happened, and its id settles it",
      async (kind, said) => {
        const { part, read, change, setWeather } = make()
        const before = await read()
        setWeather({ kind })
        const refusal = await refusalFrom(part.change("press-1", change))
        expect(refusal.kind).toBe(said)
        expect(mayHaveHappened(refusal)).toBe(true)
        setWeather({ kind: "fine" })
        await part.change("press-1", change)
        const once = await read()
        expect(once).not.toEqual(before)
        await part.change("press-1", change)
        expect(await read()).toEqual(once)
      },
    )

    it.each(met)(
      "[CLOUDUI-004|test|typed-refusal] %s says why, and nothing changes",
      async (kind, saidOf) => {
        const { part, read, change, setWeather, refused = timeUsedUp } = make()
        const said = saidOf(refused)
        const before = await read()
        setWeather(kind === "refused" ? { kind, refusal: refused } : { kind })
        expect(await refusalFrom(read())).toEqual(said)
        expect(await refusalFrom(part.change("press-1", change))).toEqual(said)
        expect(mayHaveHappened(said)).toBe(false)
        setWeather({ kind: "fine" })
        expect(await read()).toEqual(before)
      },
    )

    it("[CLOUDUI-004|test|malformed-answer] an answer it cannot read is refused, never guessed", async () => {
      const { part, read, change, setWeather } = make()
      setWeather({ kind: "malformed" })
      expect(await refusalFrom(read())).toEqual({ kind: "malformed" })
      const refusal = await refusalFrom(part.change("press-1", change))
      expect(mayHaveHappened(refusal)).toBe(true)
    })

    it("[CLOUDUI-005|test|slow-answer] a slow answer comes when its time has passed", async () => {
      const { read, setWeather, passTime } = make()
      setWeather({ kind: "slow" })
      let answered = false
      const reading = read().then(() => (answered = true))
      await turns()
      expect(answered).toBe(false)
      for (let passed = 0; passed < 5 && !answered; passed += 1) {
        passTime()
        await turns()
      }
      await reading
      expect(answered).toBe(true)
    })

    it("[CLOUDUI-002|test|changed-elsewhere] a follower hears of a change made elsewhere", async () => {
      const { part, read, passTime, changeElsewhere } = make()
      const before = await read()
      let heard = 0
      part.follow(() => (heard += 1))
      await changeElsewhere()
      passTime()
      await turns()
      expect(heard).toBeGreaterThan(0)
      expect(await read()).not.toEqual(before)
    })

    it("[CLOUDUI-002|test|told-of-changes] a follower hears of a change until it stops", async () => {
      const { part, change, other } = make()
      let heard = 0
      const stop = part.follow(() => (heard += 1))
      await part.change("press-1", change)
      expect(heard).toBeGreaterThan(0)
      stop()
      const before = heard
      await part.change("press-2", other)
      expect(heard).toBe(before)
    })
  })
}

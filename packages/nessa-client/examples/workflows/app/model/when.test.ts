import { describe, expect, it } from "vitest"

import {
  aheadShort,
  aheadWords,
  sameStarts,
  startsOf,
  startsMark,
  startsWords,
  steady,
  whenOf,
  whenPicked,
  zoneFor,
  type When,
} from "./when"

const zone = "Europe/Oslo"
const at = { hour: 9, minute: 5 }
const cron = (text: string) => ({ cron: text, timeZone: zone })
const time = (hour: number, minute: number) =>
  new Date(2000, 0, 1, hour, minute).toLocaleTimeString(undefined, {
    hour: "numeric",
    minute: "2-digit",
  })

describe("when a workflow starts", () => {
  it("[WORKFLOW-034|test|reads-as-words] says a schedule in words", () => {
    const words = (text: string) => startsWords(cron(text), zone)
    expect(words("*/10 * * * *")).toBe("Every 10 minutes")
    expect(words("0 * * * *")).toBe("Every hour")
    expect(words("5 9 * * *")).toBe(`Every day at ${time(9, 5)}`)
    expect(words("0 17 * * MON-FRI")).toBe(`Every weekday at ${time(17, 0)}`)
    expect(words("0 9 * * 1,4,7")).toBe(
      `Every Sunday, Monday and Thursday at ${time(9, 0)}`,
    )
    expect(words("0 9 22 * *")).toBe(`On the 22nd of every month at ${time(9, 0)}`)
    expect(startsWords(cron("0 9 * * *"), "America/New_York")).toBe(
      `Every day at ${time(9, 0)}, Oslo time`,
    )
    expect(startsWords(cron("*/10 * * * *"), "America/New_York")).toBe("Every 10 minutes")
    expect(startsMark(cron("0 9 * * 1,4"), zone)).toEqual({
      name: "Mon, Thu",
      note: time(9, 0),
      title: `Mon, Thu, ${time(9, 0)}`,
    })
    expect(startsMark(cron("0 9 * * 1,2,3,4"), zone).name).toBe("4 days a week")
    expect(startsMark(cron("*/10 * * * *"), zone).note).toBe("")
    expect(startsMark(cron("0 9 * * *"), "America/New_York").note).toBe(
      `${time(9, 0)}, Oslo time`,
    )
  })

  it("[WORKFLOW-034|test|reads-as-words] says of any other schedule only that it has one", () => {
    for (const other of [
      "7 * * * *",
      "*/7 * * * *",
      "0 9 1 1 *",
      "0 9 1 * 1",
      "0 9,12 * * *",
      "0 9 * * 5-1",
      "0 9 * * 1#2",
      "0 9 * * 1-2-3",
      "0 24 * * *",
      "0 9 32 * *",
      "0 0 9 * * *",
      "",
    ])
      expect(whenOf(cron(other)), other).toEqual({ often: "own" })
    expect(startsWords(cron("7 * * * *"), zone)).toBe("On its own schedule")
  })

  it("[WORKFLOW-034|test|set-in-the-window] reads back everything that can be picked", () => {
    const days = Array.from({ length: 126 }, (_, bits) =>
      [0, 1, 2, 3, 4, 5, 6].filter((day) => ((bits + 1) >> day) & 1),
    ).filter((each) => each.join() !== "1,2,3,4,5")
    const picked: readonly When[] = [
      ...steady.map((every) => ({ often: "minutes", every }) as const),
      { often: "day", ...at },
      { often: "weekdays", ...at },
      ...days.map((each) => ({ often: "days", days: each, ...at }) as const),
      ...Array.from({ length: 31 }, (_, day) => ({
        often: "month" as const,
        day: day + 1,
        ...at,
      })),
      { often: "once", date: "2027-02-03", ...at },
    ]
    for (const when of picked) {
      const starts = when.often === "own" ? undefined : startsOf(when, zone)
      expect(starts && whenOf(starts)).toEqual(when)
    }
  })

  it("[WORKFLOW-034|test|set-in-the-window] keeps the time zone of a time of day, and of nothing else", () => {
    expect(zoneFor(cron("0 9 * * *"), "America/New_York")).toBe(zone)
    expect(zoneFor(cron("*/10 * * * *"), "America/New_York")).toBe("America/New_York")
    expect(zoneFor(cron("7 * * * *"), "America/New_York")).toBe("America/New_York")
    expect(zoneFor({ atMs: 1 }, zone)).toBe(zone)
    expect(zoneFor(undefined, zone)).toBe(zone)
  })

  it("[WORKFLOW-034|test|set-in-the-window] keeps the time when how often changes, and waits for a day for once", () => {
    const daily = whenOf(cron("5 9 * * *"))
    expect(whenPicked("weekdays", daily)).toEqual({ often: "weekdays", ...at })
    const once = whenPicked("once", daily)
    expect(once).toEqual({ often: "once", ...at })
    expect(once.often === "once" && startsOf(once, zone)).toBeUndefined()
    expect(whenPicked("day", undefined)).toEqual({ often: "day", hour: 9, minute: 0 })
    expect(whenPicked("days", { often: "weekdays", ...at })).toEqual({
      often: "days",
      days: [1, 2, 3, 4, 5],
      ...at,
    })
  })

  it("[WORKFLOW-034|test|off-and-on] says what is ahead, that it has passed, or why it is off", () => {
    const starts = { atMs: new Date(2027, 1, 3, 9, 5).getTime() }
    expect(aheadWords({ starts, nextAtMs: starts.atMs })).toContain(time(9, 5))
    expect(aheadWords({ starts })).toBe("This time has passed.")
    expect(aheadWords({ starts: cron("0 9 * * *") })).toBe("")
    expect(aheadWords({ starts, off: "failing" })).toContain("three runs in a row")
    expect(aheadShort({ starts, off: "failing" })).toBe("No longer starts by itself")
    const next = { starts, nextAtMs: starts.atMs }
    expect(aheadShort(next)).toBe(aheadWords(next))
    expect(sameStarts(cron("0 9 * * *"), cron("0 9 * * *"))).toBe(true)
    expect(sameStarts(cron("0 9 * * *"), undefined)).toBe(false)
  })
})

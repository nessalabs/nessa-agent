import { describe, expect, it } from "vitest"
import {
  choiceTime,
  defaultPresets,
  monthDays,
  presetTime,
  readPresets,
  readTime,
  whenLabel,
  whenOptions,
  whenWords,
} from "./times"

const wednesday = new Date(2026, 11, 30, 15, 2).getTime()
const at = (day: number, hour: number, minute = 0) =>
  new Date(2026, 11, day, hour, minute).getTime()

describe("reminder times", () => {
  it("[CHATREMIND-004|test|what-a-preset-means] turns each preset into its time", () => {
    const time = (when: string, minutes = 540) =>
      presetTime({ when, at: minutes }, wednesday)
    expect(time("m60")).toBe(at(30, 16, 5))
    expect(time("d0", 1080)).toBe(at(30, 18))
    expect(time("d1")).toBe(at(31, 9))
    expect(time("w1")).toBe(at(35, 9))
    expect(time("w3")).toBe(at(37, 9))
    for (const { id } of whenOptions)
      if (id !== "d0") expect(time(id)).toBeGreaterThan(wednesday)
  })

  it("[CHATREMIND-004|test|unreadable-presets-are-the-first-four] reads kept presets, or none of them", () => {
    const kept = [
      { when: "m15", at: 0 },
      { when: "d0", at: 1439 },
      { when: "d7", at: 60 },
      { when: "w0", at: 600 },
    ]
    expect(readPresets(JSON.stringify(kept))).toEqual(kept)
    const bad = [
      null,
      "",
      "{",
      "null",
      "[null,null,null,null]",
      JSON.stringify(kept.slice(1)),
      JSON.stringify([...kept.slice(1), { when: "x", at: 1 }]),
      JSON.stringify([...kept.slice(1), { when: "d1", at: 1440 }]),
      JSON.stringify([...kept.slice(1), { when: "d1" }]),
    ]
    for (const each of bad) expect(readPresets(each)).toEqual(defaultPresets)
  })

  it("[CHATREMIND-008|test|what-a-typed-time-means] reads times as people type them", () => {
    const read = Object.fromEntries(
      ["9", "9:30 am", "930pm", "12 am", "12pm", "17:45", "9:30 a.m."].map((text) => [
        text,
        readTime(text),
      ]),
    )
    expect(read).toEqual({
      "9": 540,
      "9:30 am": 570,
      "930pm": 1290,
      "12 am": 0,
      "12pm": 720,
      "17:45": 1065,
      "9:30 a.m.": 570,
    })
    for (const text of ["", "24", "13 pm", "0 am", "9:75", "soon"])
      expect(readTime(text)).toBeNull()
  })

  it("[CHATREMIND-008|test|a-month-in-whole-weeks] lays every month out in whole weeks from Sunday", () => {
    for (let month = 0; month < 48; month++) {
      const days = monthDays(2026 + Math.floor(month / 12), month % 12)
      const own = days.filter((each) => each.isInMonth)
      expect(days.length).toBe(42)
      expect(days[0]?.date.getDay()).toBe(0)
      expect(own.map(({ date }) => date.getDate())).toEqual(own.map((_, day) => day + 1))
      expect(own.length).toBe(new Date(2026, month + 1, 0).getDate())
    }
  })

  it("says when in words that fit how far off it is", () => {
    expect(whenLabel(at(30, 18), wednesday)).toBe("Today, 6:00 PM")
    expect(whenLabel(at(31, 9), wednesday)).toBe("Tomorrow, 9:00 AM")
    expect(whenWords(at(31, 9), wednesday)).toBe("tomorrow, 9:00 AM")
    expect(whenLabel(at(33, 9), wednesday)).toBe("Sat, 9:00 AM")
    expect(whenLabel(at(45, 9), wednesday)).toBe("Jan 14, 9:00 AM")
    expect(choiceTime(at(30, 18), wednesday)).toBe("6:00 PM")
    expect(choiceTime(at(35, 9), wednesday)).toBe("Mon 9:00 AM")
  })
})

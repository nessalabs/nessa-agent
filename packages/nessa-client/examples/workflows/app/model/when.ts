import type { WorkflowScheduleOff, WorkflowStarts, WorkflowSummary } from "@nessa/client"

interface AtTime {
  readonly hour: number
  readonly minute: number
}

export type When =
  | ({ readonly often: "once"; readonly date?: string } & AtTime)
  | { readonly often: "minutes"; readonly every: number }
  | ({ readonly often: "day" } & AtTime)
  | ({ readonly often: "weekdays" } & AtTime)
  | ({ readonly often: "days"; readonly days: readonly number[] } & AtTime)
  | ({ readonly often: "month"; readonly day: number } & AtTime)
  | { readonly often: "own" }

export type Often = When["often"]

export const steady: readonly number[] = [5, 10, 15, 20, 30, 60]

const names = [
  "Sunday",
  "Monday",
  "Tuesday",
  "Wednesday",
  "Thursday",
  "Friday",
  "Saturday",
] as const

export const dayName = (day: number) => names[day % 7] ?? ""

function numberIn(text: string, least: number, most: number): number | undefined {
  if (!/^\d{1,2}$/.test(text)) return undefined
  const value = Number(text)
  return value >= least && value <= most ? value : undefined
}

function daysOf(text: string): readonly number[] | undefined {
  const found = new Set<number>()
  const read = (part: string) => {
    const named = names.findIndex((name) => name.slice(0, 3).toUpperCase() === part)
    return named === -1 ? numberIn(part, 0, 7) : named
  }
  for (const part of text.toUpperCase().split(",")) {
    const [first, last = first, ...more] = part.split("-").map(read)
    if (first === undefined || last === undefined || last < first || more.length > 0)
      return undefined
    for (let day = first; day <= last; day += 1) found.add(day % 7)
  }
  return [...found].sort((a, b) => a - b)
}

export function whenOf(starts: WorkflowStarts): When {
  const { atMs, cron = "" } = starts
  if (atMs !== undefined) return { often: "once", date: dateText(atMs), ...timeIn(atMs) }
  const own: When = { often: "own" }
  const [minutes = "", hours = "", day = "", month = "", days = "", ...more] = cron
    .trim()
    .split(/\s+/)
  if (month !== "*" || more.length > 0) return own
  if (hours === "*" && day === "*" && days === "*") {
    const every = minutes === "0" ? 60 : Number(/^\*\/(\d+)$/.exec(minutes)?.[1])
    return steady.includes(every) ? { often: "minutes", every } : own
  }
  const minute = numberIn(minutes, 0, 59)
  const hour = numberIn(hours, 0, 23)
  if (minute === undefined || hour === undefined) return own
  if (day !== "*") {
    const of = numberIn(day, 1, 31)
    return of === undefined || days !== "*"
      ? own
      : { often: "month", day: of, hour, minute }
  }
  if (days === "*") return { often: "day", hour, minute }
  const on = daysOf(days)
  if (!on) return own
  if (on.length === 7) return { often: "day", hour, minute }
  return on.join() === "1,2,3,4,5"
    ? { often: "weekdays", hour, minute }
    : { often: "days", days: on, hour, minute }
}

export function startsOf(
  when: Exclude<When, { often: "own" }>,
  timeZone: string,
): WorkflowStarts | undefined {
  if (when.often === "once") {
    const atMs = when.date === undefined ? undefined : onDate(when.date, when)
    return atMs === undefined ? undefined : { atMs }
  }
  if (when.often === "minutes")
    return { cron: when.every === 60 ? "0 * * * *" : `*/${when.every} * * * *`, timeZone }
  const at = `${when.minute} ${when.hour}`
  const on = {
    day: "* * *",
    weekdays: "* * 1-5",
    days: `* * ${when.often === "days" ? when.days.join(",") : "*"}`,
    month: `${when.often === "month" ? when.day : "*"} * *`,
  }
  return { cron: `${at} ${on[when.often]}`, timeZone }
}

export const sameStarts = (
  a: WorkflowStarts | undefined,
  b: WorkflowStarts | undefined,
) => a?.atMs === b?.atMs && a?.cron === b?.cron && a?.timeZone === b?.timeZone

function clock({ hour, minute }: AtTime): string {
  return new Date(2000, 0, 1, hour, minute).toLocaleTimeString(undefined, {
    hour: "numeric",
    minute: "2-digit",
  })
}

function timeIn(ms: number): AtTime {
  const at = new Date(ms)
  return { hour: at.getHours(), minute: at.getMinutes() }
}

const clockOf = (ms: number) => clock(timeIn(ms))

function dateOf(ms: number, weekday: "long" | "short", month: "long" | "short"): string {
  return new Date(ms).toLocaleDateString(undefined, { weekday, month, day: "numeric" })
}

export function nth(day: number): string {
  const tens = Math.floor(day / 10)
  const ending = tens === 1 ? "th" : (["th", "st", "nd", "rd"][day % 10] ?? "th")
  return `${day}${ending}`
}

function and(words: readonly string[]): string {
  const last = words.at(-1) ?? ""
  return words.length < 2 ? last : `${words.slice(0, -1).join(", ")} and ${last}`
}

function everyWords(every: number): string {
  return every === 60 ? "Every hour" : `Every ${every} minutes`
}

const isAtTime = ({ often }: When) =>
  often === "day" || often === "weekdays" || often === "days" || often === "month"

export function zoneFor(starts: WorkflowStarts | undefined, here: string): string {
  return starts?.timeZone && isAtTime(whenOf(starts)) ? starts.timeZone : here
}

export function elsewhere(starts: WorkflowStarts | undefined, here: string): string {
  const zone = zoneFor(starts, here)
  return zone === here
    ? ""
    : `${(zone.split("/").at(-1) ?? zone).replaceAll("_", " ")} time`
}

export function startsWords(starts: WorkflowStarts, here: string): string {
  const when = whenOf(starts)
  const there = elsewhere(starts, here)
  const zone = there && `, ${there}`
  switch (when.often) {
    case "own":
      return "On its own schedule"
    case "minutes":
      return everyWords(when.every)
    case "once":
      return `On ${dateOf(starts.atMs ?? 0, "long", "long")} at ${clock(when)}`
    case "day":
      return `Every day at ${clock(when)}${zone}`
    case "weekdays":
      return `Every weekday at ${clock(when)}${zone}`
    case "days":
      return `Every ${and(when.days.map(dayName))} at ${clock(when)}${zone}`
    case "month":
      return `On the ${nth(when.day)} of every month at ${clock(when)}${zone}`
  }
}

function often(when: When, atMs = 0): string {
  switch (when.often) {
    case "own":
      return "Its own schedule"
    case "minutes":
      return everyWords(when.every)
    case "once":
      return dateOf(atMs, "short", "short")
    case "day":
      return "Every day"
    case "weekdays":
      return "Weekdays"
    case "days":
      return when.days.length > 3
        ? `${when.days.length} days a week`
        : when.days.map((day) => dayName(day).slice(0, 3)).join(", ")
    case "month":
      return `The ${nth(when.day)}`
  }
}

const joined = (...words: readonly string[]) => words.filter(Boolean).join(", ")

export function startsMark(starts: WorkflowStarts, here: string) {
  const when = whenOf(starts)
  const at = "hour" in when ? clock(when) : ""
  const [name, there] = [often(when, starts.atMs), elsewhere(starts, here)]
  return { name, note: joined(at, there), title: joined(name, at) }
}

const offs: Readonly<Record<WorkflowScheduleOff, string>> = {
  not_allowed: "It stopped starting by itself: who saved it last may not start it now.",
  unfinished: "It stopped starting by itself, because a few things are missing.",
  failing: "It stopped starting by itself after three runs in a row didn't finish.",
  daily_limit: "It stopped starting by itself: 500 starts in a day is the most.",
}

export type Ahead = Pick<WorkflowSummary, "starts" | "nextAtMs" | "off">

export function aheadWords({ starts, nextAtMs, off }: Ahead): string {
  if (off !== undefined) return offs[off]
  if (nextAtMs !== undefined)
    return `Next: ${dateOf(nextAtMs, "long", "long")} at ${clockOf(nextAtMs)}.`
  return starts?.atMs === undefined ? "" : "This time has passed."
}

export const aheadShort = (ahead: Ahead): string =>
  ahead.off === undefined ? aheadWords(ahead) : "No longer starts by itself"

const two = (value: number) => String(value).padStart(2, "0")

export const timeText = ({ hour, minute }: AtTime) => `${two(hour)}:${two(minute)}`

function dateText(ms: number): string {
  const at = new Date(ms)
  return `${at.getFullYear()}-${two(at.getMonth() + 1)}-${two(at.getDate())}`
}

function onDate(date: string, { hour, minute }: AtTime): number | undefined {
  const [year = 0, month = 0, day = 0] = date.split("-").map(Number)
  const ms = new Date(year, month - 1, day, hour, minute).getTime()
  return Number.isNaN(ms) || year < 2000 ? undefined : ms
}

export function whenPicked(often: Often, before: When | undefined): When {
  const at =
    before && "hour" in before
      ? { hour: before.hour, minute: before.minute }
      : { hour: 9, minute: 0 }
  switch (often) {
    case "own":
      return { often }
    case "minutes":
      return { often, every: 30 }
    case "days":
      return { often, days: before?.often === "weekdays" ? [1, 2, 3, 4, 5] : [1], ...at }
    case "month":
      return { often, day: 1, ...at }
    default:
      return { often, ...at }
  }
}

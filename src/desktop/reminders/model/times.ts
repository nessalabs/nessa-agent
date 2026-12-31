export interface Preset {
  readonly when: string
  readonly at: number
}

export interface WhenOption {
  readonly id: string
  readonly label: string
  readonly section: "Hours" | "Days" | "Weekdays"
}

const weekdays = [
  "Sunday",
  "Monday",
  "Tuesday",
  "Wednesday",
  "Thursday",
  "Friday",
  "Saturday",
]

export const whenOptions: readonly WhenOption[] = [
  { id: "m15", label: "In 15 minutes", section: "Hours" },
  { id: "m30", label: "In 30 minutes", section: "Hours" },
  { id: "m60", label: "In an hour", section: "Hours" },
  { id: "m120", label: "In 2 hours", section: "Hours" },
  { id: "m240", label: "In 4 hours", section: "Hours" },
  { id: "d0", label: "Today", section: "Days" },
  { id: "d1", label: "Tomorrow", section: "Days" },
  { id: "d2", label: "In 2 days", section: "Days" },
  { id: "d3", label: "In 3 days", section: "Days" },
  { id: "d7", label: "In a week", section: "Days" },
  { id: "d14", label: "In 2 weeks", section: "Days" },
  { id: "d30", label: "In 30 days", section: "Days" },
  ...[1, 2, 3, 4, 5, 6, 0].map((day) => ({
    id: `w${day}`,
    label: `On ${weekdays[day]}`,
    section: "Weekdays" as const,
  })),
]

const nine = 9 * 60

export const defaultPresets: readonly Preset[] = [
  { when: "m60", at: nine },
  { when: "d1", at: nine },
  { when: "d3", at: nine },
  { when: "w1", at: nine },
]

export function readPresets(stored: unknown): readonly Preset[] {
  if (typeof stored !== "string") return defaultPresets
  try {
    const read = JSON.parse(stored) as readonly Partial<Preset>[]
    const fits =
      Array.isArray(read) &&
      read.length === defaultPresets.length &&
      read.every(
        ({ when, at }) =>
          whenOptions.some(({ id }) => id === when) &&
          Number.isInteger(at) &&
          Number(at) >= 0 &&
          Number(at) < 24 * 60,
      )
    return fits ? read.map(({ when = "", at = nine }) => ({ when, at })) : defaultPresets
  } catch {
    return defaultPresets
  }
}

export const hasTime = ({ when }: Preset) => !when.startsWith("m")

export function dayAt(days: number, minutes: number, now: number): number {
  const date = new Date(now)
  return new Date(
    date.getFullYear(),
    date.getMonth(),
    date.getDate() + days,
    0,
    minutes,
  ).getTime()
}

export const morningIn = (days: number, now: number) => dayAt(days, nine, now)

export function presetTime({ when, at }: Preset, now: number): number {
  const amount = Number(when.slice(1))
  if (when.startsWith("m")) {
    const fives = 300_000
    return Math.ceil((now + amount * 60_000) / fives) * fives
  }
  if (when.startsWith("d")) return dayAt(amount, at, now)
  return dayAt((amount - new Date(now).getDay() + 7) % 7 || 7, at, now)
}

export const presetLabel = ({ when }: Preset) =>
  whenOptions.find((each) => each.id === when)?.label ?? ""

export interface MonthDay {
  readonly date: Date
  readonly isInMonth: boolean
}

export function monthDays(year: number, month: number): readonly MonthDay[] {
  const lead = new Date(year, month, 1).getDay()
  return Array.from({ length: 6 * 7 }, (_, at) => {
    const date = new Date(year, month, at - lead + 1)
    return { date, isInMonth: date.getMonth() === month }
  })
}

export function readTime(text: string): number | null {
  const found = /^\s*(\d{1,2})(?::?(\d{2}))?\s*([ap])?\.?m?\.?\s*$/i.exec(text)
  if (!found) return null
  const [, hours, minutes = "0", half] = found
  let hour = Number(hours)
  if (Number(minutes) > 59 || hour > 23 || (half && (hour < 1 || hour > 12))) return null
  if (half) hour = (hour % 12) + (half.toLowerCase() === "p" ? 12 : 0)
  return hour * 60 + Number(minutes)
}

export const minutesLabel = (minutes: number) =>
  time.format(new Date(2026, 0, 1, 0, minutes))

const time = new Intl.DateTimeFormat("en-US", { hour: "numeric", minute: "2-digit" })
const weekday = new Intl.DateTimeFormat("en-US", { weekday: "short" })
const monthDay = new Intl.DateTimeFormat("en-US", { month: "short", day: "numeric" })

export function daysAway(at: number, now: number): number {
  const start = (value: number) => new Date(value).setHours(0, 0, 0, 0)
  return Math.round((start(at) - start(now)) / 86_400_000)
}

export function whenWords(at: number, now: number): string {
  const days = daysAway(at, now)
  const day =
    days === 0
      ? "today"
      : days === 1
        ? "tomorrow"
        : days > 1 && days < 7
          ? weekday.format(at)
          : monthDay.format(at)
  return `${day}, ${time.format(at)}`
}

export function whenLabel(at: number, now: number): string {
  const words = whenWords(at, now)
  return words.charAt(0).toUpperCase() + words.slice(1)
}

export function choiceDay(at: number, now: number): string {
  const days = daysAway(at, now)
  if (days === 0 || at - now < 6 * 3_600_000) return ""
  return days < 7 ? weekday.format(at) : monthDay.format(at)
}

export const timeOfDay = (at: number) => time.format(at)

export const choiceTime = (at: number, now: number) =>
  `${choiceDay(at, now)} ${timeOfDay(at)}`.trimStart()

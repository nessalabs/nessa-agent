export type UsageWindowId = "month" | "lastMonth" | "week" | "today"

export const usageWindows: readonly {
  readonly id: UsageWindowId
  readonly label: string
}[] = [
  { id: "month", label: "This month" },
  { id: "lastMonth", label: "Last month" },
  { id: "week", label: "Last 7 days" },
  { id: "today", label: "Today" },
]

export interface UsageWindow {
  readonly from: string
  readonly to: string
}

const dayMs = 86_400_000

function utcDay(ms: number): string {
  return new Date(ms).toISOString().slice(0, 10)
}

function startOfUtcDay(ms: number): number {
  return ms - (((ms % dayMs) + dayMs) % dayMs)
}

function startOfUtcMonth(ms: number, monthsAhead: number): number {
  const at = new Date(ms)
  return Date.UTC(at.getUTCFullYear(), at.getUTCMonth() + monthsAhead, 1)
}

export function usageWindow(id: UsageWindowId, nowMs: number): UsageWindow {
  const today = startOfUtcDay(nowMs)
  switch (id) {
    case "month":
      return {
        from: utcDay(startOfUtcMonth(nowMs, 0)),
        to: utcDay(startOfUtcMonth(nowMs, 1)),
      }
    case "lastMonth":
      return {
        from: utcDay(startOfUtcMonth(nowMs, -1)),
        to: utcDay(startOfUtcMonth(nowMs, 0)),
      }
    case "week":
      return { from: utcDay(today - 6 * dayMs), to: utcDay(today + dayMs) }
    case "today":
      return { from: utcDay(today), to: utcDay(today + dayMs) }
  }
}

export function daysOf(window: UsageWindow): readonly string[] {
  const days: string[] = []
  const end = Date.parse(`${window.to}T00:00:00Z`)
  for (let at = Date.parse(`${window.from}T00:00:00Z`); at < end; at += dayMs)
    days.push(utcDay(at))
  return days
}

const shortDay = new Intl.DateTimeFormat("en-US", {
  month: "short",
  day: "numeric",
  timeZone: "UTC",
})

export function dayLabel(day: string): string {
  return shortDay.format(Date.parse(`${day}T00:00:00Z`))
}

export function lastDayOf(window: UsageWindow): string {
  return utcDay(Date.parse(`${window.to}T00:00:00Z`) - dayMs)
}

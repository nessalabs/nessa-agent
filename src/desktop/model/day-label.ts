const clock = new Intl.DateTimeFormat(undefined, { hour: "2-digit", minute: "2-digit" })
const weekday = new Intl.DateTimeFormat(undefined, { weekday: "long" })
const monthDay = new Intl.DateTimeFormat(undefined, { month: "short", day: "numeric" })

export function startOfDay(at: number): number {
  const date = new Date(at)
  return new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime()
}

export function clockTime(atMs: number): string {
  return clock.format(atMs)
}

export function dayLabel(atMs: number, now: number): string {
  const days = Math.round((startOfDay(now) - startOfDay(atMs)) / 86_400_000)
  if (days <= 0) return "Today"
  if (days === 1) return "Yesterday"
  if (days < 7) return weekday.format(atMs)
  return monthDay.format(atMs)
}

export function dayAndTime(atMs: number, now: number): string {
  return `${dayLabel(atMs, now)} ${clockTime(atMs)}`
}

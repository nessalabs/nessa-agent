const monthDay = new Intl.DateTimeFormat("en-US", { month: "short", day: "numeric" })
const monthDayYear = new Intl.DateTimeFormat("en-US", {
  month: "short",
  day: "numeric",
  year: "numeric",
})

/** The day something happened: "Nov 14", or "Nov 14, 2023" in another year. */
export function dayOf(atMs: number, now: number): string {
  const sameYear = new Date(atMs).getFullYear() === new Date(now).getFullYear()
  return (sameYear ? monthDay : monthDayYear).format(atMs)
}

/** How long ago, as a list says it: "just now", "4m ago", "2h ago", "3d ago", then the day. */
export function ago(atMs: number, now: number): string {
  const minutes = Math.floor(Math.max(0, now - atMs) / 60_000)
  if (minutes < 1) return "just now"
  if (minutes < 60) return `${minutes}m ago`
  const hours = Math.floor(minutes / 60)
  if (hours < 24) return `${hours}h ago`
  const days = Math.floor(hours / 24)
  return days < 7 ? `${days}d ago` : dayOf(atMs, now)
}

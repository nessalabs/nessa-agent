const AT = /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2}):(\d{2})[+-]\d{2}:\d{2}$/

export const momentOf = (at: string): number => Date.parse(at)

export function clockThere(
  at: string,
  shown: Intl.DateTimeFormatOptions,
  locale?: string,
): string {
  const [, year, month, day, hour, minute] = (AT.exec(at) ?? []).map(Number)
  const wall = Date.UTC(year ?? 0, (month ?? 1) - 1, day, hour, minute)
  return new Intl.DateTimeFormat(locale, { ...shown, timeZone: "UTC" }).format(wall)
}

export function dayThere(at: string, nowMs: number): string | undefined {
  const today = momentOf(`${at.slice(0, 19)}Z`) - momentOf(at) + nowMs
  if (new Date(today).toISOString().slice(0, 10) === at.slice(0, 10)) return undefined
  return clockThere(at, { weekday: "short" })
}

export const hourThere = (at: string): number => Number(at.slice(11, 13))

export function inWords(ms: number): string {
  const minutes = Math.max(1, Math.ceil(ms / 60_000))
  const hours = Math.floor(minutes / 60)
  if (hours === 0) return `${minutes} min`
  return minutes % 60 === 0 ? `${hours} h` : `${hours} h ${minutes % 60} min`
}

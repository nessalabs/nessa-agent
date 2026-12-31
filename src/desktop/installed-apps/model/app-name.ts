const WRITTEN = new Map([["imessage", "iMessage"]])

export function appName(appId: string): string {
  const written = WRITTEN.get(appId)
  if (written) return written
  const words = appId.split(/[-_.]+/).filter((word) => word.length > 0)
  if (words.length === 0) return appId
  const [first = "", ...rest] = words
  return [first.charAt(0).toUpperCase() + first.slice(1), ...rest].join(" ")
}

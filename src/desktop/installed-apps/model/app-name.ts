export function appName(appId: string): string {
  const words = appId.split(/[-_.]+/).filter((word) => word.length > 0)
  if (words.length === 0) return appId
  const [first = "", ...rest] = words
  return [first.charAt(0).toUpperCase() + first.slice(1), ...rest].join(" ")
}

export function requestedPath(target, origin) {
  try {
    return decodeURIComponent(new URL(target ?? "", origin).pathname)
  } catch {
    return undefined
  }
}

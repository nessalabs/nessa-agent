export function liveFeedUrl(sessionUrl: string): string {
  const { protocol, host } = new URL(sessionUrl)
  if (protocol !== "ws:" && protocol !== "wss:")
    throw new TypeError("Session URL must use ws: or wss:")
  return `${protocol}//${host}/live`
}

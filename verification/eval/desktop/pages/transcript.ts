import type { Locator } from "playwright"

export async function isAtEnd(transcript: Locator): Promise<boolean> {
  if ((await transcript.count()) === 0) return false
  return transcript.evaluate(
    (element) => element.scrollHeight - element.scrollTop - element.clientHeight < 2,
  )
}

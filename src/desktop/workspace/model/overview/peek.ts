import type { Activity, Message, Transcript } from "../transcript"

export const peekParts = 24

export interface Peek {
  readonly asked: Message | null
  readonly since: readonly Message[]
  readonly activity: Activity | null
}

export function peekOf(transcript: Transcript, limit = peekParts): Peek {
  const messages = transcript.messages
  let last = messages.length - 1
  while (last >= 0 && messages[last].role !== "user") last--
  const since: Message[] = []
  let room = limit
  for (let index = messages.length - 1; index > last; index--) {
    if (
      messages[index].role === "note" ||
      messages[index].role === "unreadable" ||
      messages[index].role === "unreadable-overflow" ||
      messages[index].role === "handoff"
    )
      continue
    const message = withoutCards(messages[index])
    if (message.parts.length === 0 && messages[index].parts.length > 0) continue
    if (room === 0) continue
    const drawn =
      message.parts.length <= room
        ? message
        : { ...message, parts: message.parts.slice(-room) }
    since.unshift(drawn)
    room -= drawn.parts.length
  }
  return {
    asked: last === -1 ? null : messages[last],
    since,
    activity: transcript.activity,
  }
}

const isCard = (part: Message["parts"][number]) =>
  part.kind === "widget" || part.kind === "file"

function withoutCards(message: Message): Message {
  const planned = "plan" in message && message.plan !== undefined
  if (!planned && !message.parts.some(isCard)) return message
  const parts = message.parts.filter((part) => !isCard(part))
  if (!("plan" in message)) return { ...message, parts }
  const { plan: _plan, ...rest } = message
  return { ...rest, parts }
}

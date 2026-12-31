import type { MessageEntry } from "@nessa/client"

const APART_MS = 60 * 60 * 1000

export interface Line {
  readonly entry: MessageEntry
  readonly reactions: readonly MessageEntry[]
  readonly afterPause: boolean
  readonly starts: boolean
  readonly ends: boolean
}

const writer = ({ fromMe, from }: MessageEntry) => (fromMe ? "me" : (from?.address ?? ""))

export function linesOf(entries: readonly MessageEntry[]): readonly Line[] {
  const here = new Set(entries.map(({ messageId }) => messageId))
  const reactions = new Map<string, Map<string, MessageEntry>>()
  const said: MessageEntry[] = []
  for (const entry of entries) {
    const to = entry.reaction?.to
    if (to === undefined || !here.has(to)) said.push(entry)
    else {
      const own = reactions.get(to) ?? new Map<string, MessageEntry>()
      reactions.set(to, own.set(writer(entry), entry))
    }
  }
  const pauses = said.map(
    (entry, at) => entry.at.unixMs - (said[at - 1]?.at.unixMs ?? -Infinity) > APART_MS,
  )
  const starts = said.map((entry, at) => {
    const before = said[at - 1]
    return !before || pauses[at] === true || writer(before) !== writer(entry)
  })
  return said.map((entry, at) => ({
    entry,
    reactions: [...(reactions.get(entry.messageId)?.values() ?? [])],
    afterPause: pauses[at] === true,
    starts: starts[at] === true,
    ends: starts[at + 1] ?? true,
  }))
}

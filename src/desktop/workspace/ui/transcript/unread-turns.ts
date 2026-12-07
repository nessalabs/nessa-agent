import type { Message, TranscriptUnread } from "../../model/transcript"

export type TranscriptRow = Message

const turnOf = (row: TranscriptRow): number | undefined =>
  row.role === "user" || row.role === "agent" ? row.turn : undefined

export const rowGroup = (row: TranscriptRow): string | undefined => {
  const turn = turnOf(row)
  return turn === undefined ? undefined : String(turn)
}

/** The newest place not read yet, or null when every place before the view is read. */
export function newestUnread(unread: TranscriptUnread | undefined): number | null {
  if (!unread) return null
  let newest: number | null = null
  for (const run of unread.runs)
    if (run.to > run.from && (newest === null || run.to - 1 > newest)) newest = run.to - 1
  for (const head of unread.heads) if (newest === null || head > newest) newest = head
  return newest
}

/**
 * The rows shown: from the newest turn back to the newest place not read yet,
 * and no further. A turn the view starts partway through keeps its reply while
 * its head is unread; anything older waits until that place is read.
 */
export function shownRows(
  messages: readonly Message[],
  unread: TranscriptUnread | undefined,
): readonly TranscriptRow[] {
  const edge = newestUnread(unread)
  if (edge === null) return messages
  const partial = unread?.heads.includes(edge) === true
  const shown = (turn: number) => turn > edge || (turn === edge && partial)
  let last = -1
  messages.forEach((message, index) => {
    const turn = turnOf(message)
    if (turn !== undefined && !shown(turn)) last = index
  })
  const first = messages.findIndex((message, index) => {
    const turn = turnOf(message)
    return index > last && turn !== undefined && shown(turn)
  })
  const from = first < 0 ? last + 1 : first
  return from === 0 ? messages : messages.slice(from)
}

export function isUnread(unread: TranscriptUnread, place: number): boolean {
  return (
    unread.heads.includes(place) ||
    unread.runs.some((run) => run.from <= place && place < run.to)
  )
}

export function growingRow(
  rows: readonly TranscriptRow[],
  unread: TranscriptUnread,
  wanted: Iterable<number>,
): string | null {
  let best: number | undefined
  for (const place of wanted)
    if (isUnread(unread, place) && (best === undefined || place > best)) best = place
  if (best === undefined || !unread.heads.includes(best)) return null
  const reply = rows.find((row) => row.role === "agent" && row.turn === best)
  return reply?.id ?? null
}

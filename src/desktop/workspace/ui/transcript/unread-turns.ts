import type { Message, TranscriptUnread } from "../../model/transcript"

export interface UnreadRow {
  readonly id: string
  readonly role: "unread"
  readonly turn: number
  readonly head: boolean
}

export type TranscriptRow = Message | UnreadRow

const turnOf = (row: TranscriptRow): number | undefined =>
  row.role === "unread" || row.role === "user" || row.role === "agent"
    ? row.turn
    : undefined

export const rowGroup = (row: TranscriptRow): string | undefined => {
  const turn = turnOf(row)
  return turn === undefined ? undefined : String(turn)
}

const standIn = (turn: number, head = false): UnreadRow => ({
  id: `${head ? "head" : "unread"}:${turn}`,
  role: "unread",
  turn,
  head,
})

export function withUnread(
  messages: readonly Message[],
  unread: TranscriptUnread | undefined,
): readonly TranscriptRow[] {
  if (!unread || (unread.runs.length === 0 && unread.heads.length === 0)) return messages
  const rows: TranscriptRow[] = []
  const heads = new Set(unread.heads)
  let run = 0
  let next = unread.runs[0]?.from
  const standInsBefore = (turn: number) => {
    while (next !== undefined && next < turn) {
      rows.push(standIn(next))
      next += 1
      const current = unread.runs[run]
      if (current && next >= current.to) {
        run += 1
        next = unread.runs[run]?.from
      }
    }
  }
  for (const message of messages) {
    const turn = turnOf(message)
    if (turn !== undefined) {
      standInsBefore(turn)
      if (message.role === "agent" && heads.delete(turn)) rows.push(standIn(turn, true))
    }
    rows.push(message)
  }
  standInsBefore(Number.POSITIVE_INFINITY)
  for (const head of [...heads].sort((a, b) => a - b)) {
    const at = rows.findIndex((row) => {
      const turn = row.role === "unread" ? undefined : turnOf(row)
      return turn !== undefined && turn > head
    })
    rows.splice(at < 0 ? rows.length : at, 0, standIn(head, true))
  }
  return rows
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

export function turnHeight(
  rows: readonly TranscriptRow[],
  sizes: ReadonlyMap<string, number>,
  gap: number,
  fallback: number,
): number {
  let sum = 0
  let count = 0
  for (const row of rows) {
    if (row.role === "unread") continue
    const size = sizes.get(row.id)
    if (size === undefined) continue
    sum += size
    count += 1
  }
  if (count < 4) return fallback
  return Math.round(Math.min(1600, Math.max(120, (sum / count) * 2 + gap)))
}

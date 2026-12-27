export const liveFeedEnds = [
  "ended",
  "not_allowed",
  "not_found",
  "too_slow",
  "closing",
  "busy",
  "lost",
  "failed",
] as const

export type LiveFeedEnd = (typeof liveFeedEnds)[number]

export interface LiveFeedReader {
  packet(packet: Uint8Array<ArrayBuffer>): void | Promise<void>
  ended?(why: LiveFeedEnd): void
}

export interface LiveFeed {
  close(): void
}

export interface LiveFeeds {
  open(ticket: string, reader: LiveFeedReader): LiveFeed
}

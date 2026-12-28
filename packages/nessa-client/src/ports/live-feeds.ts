import type { LiveFeedEnd } from "../domain/live-feed-end.js"

export type { LiveFeedEnd }

export interface LiveFeedReader {
  packet(packet: Uint8Array<ArrayBuffer>): void | Promise<void>
  ended?(why: LiveFeedEnd): void
}

export interface OpenedFeed {
  close(): void
}

export interface LiveFeeds {
  open(ticket: string, reader: LiveFeedReader): OpenedFeed
}

export interface LiveReading {
  packet(packet: Uint8Array<ArrayBuffer>): void
  ended(why: LiveFeedEnd): void
  leave(): void
}

export interface LivePackets {
  took(): void
  close(): void
}

export type ReadLive = (from: LivePackets) => LiveReading

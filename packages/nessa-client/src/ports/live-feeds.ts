import type { LiveFeedEnd as GatewayEnd } from "../generated/product.js"

export type LiveFeedEnd = GatewayEnd | "busy" | "lost" | "failed"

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

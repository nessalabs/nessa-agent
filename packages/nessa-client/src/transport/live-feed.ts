import { liveReading } from "../application/live-reading.js"
import { LiveFeedEnd as GatewayEnd, liveFeedWire } from "../generated/product.js"
import type { LiveFeed, LiveFeedEnd, LiveFeedReader } from "../ports/live-feeds.js"

const whyOf = ({ code, reason }: CloseEvent): LiveFeedEnd =>
  (code === liveFeedWire.closeCode &&
    Object.values(GatewayEnd).find((known) => known === reason)) ||
  "lost"

export function openLiveFeed(
  socket: WebSocket,
  ticket: string,
  reader: LiveFeedReader,
): LiveFeed {
  socket.binaryType = "arraybuffer"
  let left = false
  const reading = liveReading(reader, {
    took: () => {
      if (socket.readyState === WebSocket.OPEN) socket.send(liveFeedWire.took)
    },
    close: () => {
      left = true
      if (socket.readyState !== WebSocket.CONNECTING) socket.close()
    },
  })
  socket.addEventListener("open", () => {
    socket.send(ticket)
    if (left) socket.close()
  })
  socket.addEventListener("message", ({ data }: MessageEvent<unknown>) => {
    if (data instanceof ArrayBuffer) reading.packet(new Uint8Array(data))
  })
  socket.addEventListener("error", () => {})
  socket.addEventListener("close", (event) => reading.ended(whyOf(event)))
  return { close: reading.leave }
}

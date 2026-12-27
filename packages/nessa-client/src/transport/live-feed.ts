import { liveReading } from "../application/live-reading.js"
import {
  liveFeedEnds,
  type LiveFeed,
  type LiveFeedEnd,
  type LiveFeedReader,
} from "../ports/live-feeds.js"

const saidWhy = 4000

const whyOf = ({ code, reason }: CloseEvent): LiveFeedEnd =>
  (code === saidWhy && liveFeedEnds.find((known) => known === reason)) || "lost"

export function openLiveFeed(
  socket: WebSocket,
  ticket: string,
  reader: LiveFeedReader,
): LiveFeed {
  socket.binaryType = "arraybuffer"
  const reading = liveReading(reader, {
    took: () => {
      if (socket.readyState === WebSocket.OPEN) socket.send("took")
    },
    close: () => socket.close(),
  })
  socket.addEventListener("open", () => socket.send(ticket))
  socket.addEventListener("message", ({ data }: MessageEvent<unknown>) => {
    if (data instanceof ArrayBuffer) reading.packet(new Uint8Array(data))
  })
  socket.addEventListener("error", () => {})
  socket.addEventListener("close", (event) => reading.ended(whyOf(event)))
  return { close: reading.leave }
}

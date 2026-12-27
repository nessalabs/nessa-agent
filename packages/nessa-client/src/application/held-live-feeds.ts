import type { LiveFeeds } from "../ports/live-feeds.js"

export interface FeedHolder {
  onClose(handler: () => void): () => void
}

export function heldLiveFeeds(holder: FeedHolder, open: LiveFeeds["open"]): LiveFeeds {
  return {
    open(ticket, reader) {
      let isOver = false
      let release = () => {}
      const over = () => {
        isOver = true
        release()
      }
      const feed = open(ticket, {
        packet: (packet) => reader.packet(packet),
        ended: (why) => {
          if (isOver) return
          over()
          reader.ended?.(why)
        },
      })
      release = holder.onClose(() => {
        if (isOver) return
        over()
        feed.close()
        reader.ended?.("lost")
      })
      return {
        close: () => {
          over()
          feed.close()
        },
      }
    },
  }
}

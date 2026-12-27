import type { LiveFeedEnd, LiveFeedReader } from "../ports/live-feeds.js"

export interface LiveReading {
  packet(packet: Uint8Array<ArrayBuffer>): void
  ended(why: LiveFeedEnd): void
  leave(): void
}

export function liveReading(
  reader: LiveFeedReader,
  source: { took(): void; close(): void },
): LiveReading {
  let over = false
  let turn = Promise.resolve()
  let hurry = () => {}
  const hurried = new Promise<void>((now) => (hurry = now))
  const end = (why: LiveFeedEnd) => {
    if (over) return
    over = true
    reader.ended?.(why)
  }
  return {
    packet: (packet) => {
      turn = turn.then(async () => {
        if (over) return
        try {
          await Promise.race([reader.packet(packet), hurried])
        } catch {
          source.close()
          return end("failed")
        }
        if (!over) source.took()
      })
    },
    ended: (why) => {
      hurry()
      turn = turn.then(() => end(why))
    },
    leave: () => {
      if (over) return
      over = true
      source.close()
    },
  }
}

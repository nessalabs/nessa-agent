import { afterEach, expect, it } from "vitest"
import { WebSocketServer, type WebSocket as Peer } from "ws"
import { liveFeedUrl } from "../application/gateway-http.js"
import { liveReading } from "../application/live-reading.js"
import type { LiveFeedEnd, LiveFeedReader } from "../ports/live-feeds.js"
import { openLiveFeed } from "./live-feed.js"

const servers: WebSocketServer[] = []

afterEach(() => {
  for (const server of servers.splice(0)) {
    for (const peer of server.clients) peer.terminate()
    server.close()
  }
})

async function gateway() {
  const server = new WebSocketServer({ port: 0, host: "127.0.0.1" })
  servers.push(server)
  await new Promise((done) => server.once("listening", done))
  const { port } = server.address() as { port: number }
  const heard: string[] = []
  const peer = new Promise<Peer>((found) =>
    server.once("connection", (socket) => {
      socket.on("message", (data) => {
        heard.push(String(data))
        if (heard.length === 1) found(socket)
      })
    }),
  )
  return { url: liveFeedUrl(`ws://127.0.0.1:${port}/connection`), heard, peer }
}

const soon = async (is: () => boolean) => {
  while (!is()) await new Promise((done) => setTimeout(done, 5))
}

function reader(packet: (bytes: number[]) => void | Promise<void> = () => {}) {
  const got: number[][] = []
  const ends: LiveFeedEnd[] = []
  return {
    got,
    ends,
    packet: (each: Uint8Array) => {
      got.push([...each])
      return packet([...each])
    },
    ended: (why: LiveFeedEnd) => void ends.push(why),
  }
}

const open = (socket: WebSocket, page: LiveFeedReader) =>
  openLiveFeed(socket, "secret", (from) => liveReading(page, from))

it("[FEED-007|test|waits-for-the-reader] says a packet was taken only when the reader is done with it", async () => {
  const { url, heard, peer } = await gateway()
  const done: (() => void)[] = []
  const page = reader(() => new Promise((taken) => done.push(taken)))
  open(new WebSocket(url), page)
  const from = await peer
  expect(heard).toEqual(["secret"])
  from.send(Uint8Array.of(1))
  from.send(Uint8Array.of(2))
  await soon(() => page.got.length === 1)
  expect(heard).toEqual(["secret"])
  done[0]?.()
  await soon(() => page.got.length === 2 && heard.length === 2)
  expect(heard).toEqual(["secret", "took"])
  expect(page.got).toEqual([[1], [2]])
})

it.each([
  [4000, "not_allowed", "not_allowed"],
  [4000, "a word nobody knows", "lost"],
  [1011, "ended", "lost"],
] as const)(
  "[FEED-007|test|told-why] tells why it ended after its last packet: %s %s",
  async (code, reason, why) => {
    const { url, peer } = await gateway()
    const page = reader()
    open(new WebSocket(url), page)
    const from = await peer
    from.send(Uint8Array.of(9))
    from.close(code, reason)
    await soon(() => page.ends.length > 0)
    expect(page.got).toEqual([[9]])
    expect(page.ends).toEqual([why])
  },
)

it("[FEED-007|test|told-why] tells a reader that is stuck why it ended, after what was left", async () => {
  const { url, heard, peer } = await gateway()
  const page = reader(() => new Promise(() => {}))
  open(new WebSocket(url), page)
  const from = await peer
  from.send(Uint8Array.of(1))
  from.send(Uint8Array.of(2))
  from.send(Uint8Array.of(3))
  await soon(() => page.got.length === 1)
  from.close(4000, "too_slow")
  await soon(() => page.ends.length > 0)
  expect(page.got).toEqual([[1], [2], [3]])
  expect(page.ends).toEqual(["too_slow"])
  expect(heard).toEqual(["secret"])
})

it("[FEED-007|test|closed-by-reader] uses up its ticket when it is closed before it was open", async () => {
  const { url, heard, peer } = await gateway()
  const page = reader()
  open(new WebSocket(url), page).close()
  const from = await peer
  await new Promise((done) => from.once("close", done))
  expect(heard).toEqual(["secret"])
  expect(page.ends).toEqual([])
})

it("[FEED-007|test|told-why] says lost when nothing answers", async () => {
  const page = reader()
  open(new WebSocket("ws://127.0.0.1:9/live"), page)
  await soon(() => page.ends.length > 0)
  expect(page.ends).toEqual(["lost"])
})

it("[FEED-007|test|told-why] ends a feed whose reader fails", async () => {
  const { url, heard, peer } = await gateway()
  const page = reader(() => {
    throw new Error("no picture")
  })
  open(new WebSocket(url), page)
  const from = await peer
  const closed = new Promise((done) => from.once("close", done))
  from.send(Uint8Array.of(1))
  await closed
  expect(page.ends).toEqual(["failed"])
  expect(heard).toEqual(["secret"])
})

it("[FEED-007|test|closed-by-reader] is not told of an end it made", async () => {
  const { url, peer } = await gateway()
  const page = reader()
  const feed = open(new WebSocket(url), page)
  const from = await peer
  const closed = new Promise((done) => from.once("close", done))
  feed.close()
  await closed
  await new Promise((done) => setTimeout(done, 20))
  expect(page.ends).toEqual([])
})

it("[FEED-007|test|waits-for-the-reader] is beside the connection it belongs to", () => {
  expect(liveFeedUrl("wss://gateway.example/browser/session")).toBe(
    "wss://gateway.example/live",
  )
  expect(() => liveFeedUrl("https://gateway.example")).toThrow(TypeError)
})

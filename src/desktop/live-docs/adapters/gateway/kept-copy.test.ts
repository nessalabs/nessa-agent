import { DocErrorCode, DocEndReason } from "@nessa/client/internal"
import { memoryOutboxStore } from "@nessalabs/nessa-sync-web/testing"
import { describe, expect, it, vi } from "vitest"
import {
  clock,
  memoryKeys,
  newComputer,
  newRoom,
  openWindow,
  settle,
} from "../../testing/doc-window"
import type { DocsRoom } from "../../testing/docs-room"
import { UNUSED_NUMBERS } from "./kept-copy"

const place = { scope: "gateway", stream: "trip" }
const keyed = () => newComputer(memoryOutboxStore(), memoryKeys())

async function openedOnce(room: DocsRoom, computer = keyed()) {
  const time = clock()
  const ana = await openWindow(room, "Ana", time, room.client("Ana"), computer)
  await time.pass(500)
  return { ana, computer, time }
}

const openAway = async (
  room: DocsRoom,
  computer: ReturnType<typeof newComputer>,
  client = room.client("Ana"),
) => {
  const time = clock()
  return openWindow(room, "Ana", time, client, computer, true)
}

const copiesOf = (computer: ReturnType<typeof newComputer>) => computer.store.copies()

describe("a document opened without a connection", () => {
  it("[DOCAWAY-001|test|opened-while-away] shows what it held last, also what others typed", async () => {
    const room = newRoom(1)
    const { ana, computer, time } = await openedOnce(room)
    room.add(2)
    await settle()
    await time.pass(500)
    await ana.kill()
    room.desks = []

    const again = await openAway(room, computer)
    expect(again.text()).toEqual([1, 2])
    expect(again.heard).toEqual(["joined", "away"])
    expect(again.notLive()).toBe(0)
    await again.time.pass(60_000)
    expect(again.notLive()).toBe(0)
  })

  it("[DOCAWAY-001|test|typed-then-connected] saves what was typed offline, once, and goes on live", async () => {
    const room = newRoom(1)
    const { ana, computer } = await openedOnce(room)
    await ana.kill()
    room.desks = []

    const again = await openAway(room, computer)
    await again.type(5)
    room.add(3)
    await again.wire.become("connected")
    expect(room.log).toEqual([1, 3, 5])
    expect(again.text()).toEqual([1, 3, 5])
    expect(again.heard.at(-1)).toBe("together")
    await again.time.pass(500)
    await again.kill()
    room.desks = []

    const third = await openAway(room, computer)
    expect(third.text()).toEqual([1, 3, 5])
  })

  it("[DOCAWAY-001|test|typed-while-away] shows typing that isn't sent yet after another restart", async () => {
    const room = newRoom(1)
    const { ana, computer } = await openedOnce(room)
    await ana.kill()
    const again = await openAway(room, computer)
    await again.type(5)
    await again.kill()
    const third = await openAway(room, computer)
    expect(third.text()).toEqual([1, 5])
  })

  it("[DOCAWAY-001|test|a-late-copy] keeps what the gateway gave when the disk is slow", async () => {
    const room = newRoom(1)
    const { ana, computer } = await openedOnce(room)
    await ana.kill()
    room.desks = []
    const looked = computer.store.look.bind(computer.store)
    let go = () => {}
    const slow = new Promise<void>((resolve) => (go = resolve))
    vi.spyOn(computer.store, "look").mockImplementationOnce(async (...asked) => {
      const found = await looked(...asked)
      await slow
      return found
    })
    room.add(2)
    const again = await openWindow(room, "Ana", clock(), room.client("Ana"), computer)
    go()
    await settle()
    expect(again.text()).toEqual([1, 2])
    expect(again.heard.at(-1)).toBe("together")
  })

  it("[DOCAWAY-001|test|opened-while-away] opens over the connection when the disk can't be read", async () => {
    const quiet = vi.spyOn(console, "error").mockImplementation(() => {})
    const room = newRoom(1)
    const computer = keyed()
    vi.spyOn(computer.store, "look").mockRejectedValue(new Error("broken"))
    const { ana } = await openedOnce(room, computer)
    expect(ana.text()).toEqual([1])
    await ana.type(4)
    expect(room.log).toEqual([1, 4])
    quiet.mockRestore()
  })
})

describe("typing in a document opened without a connection", () => {
  it("[DOCAWAY-002|test|two-windows-two-numbers] gives each window a number that nobody had", async () => {
    const room = newRoom(1)
    const { ana, computer } = await openedOnce(room)
    const first = ana.writer()
    await ana.kill()
    const [one, two] = [await openAway(room, computer), await openAway(room, computer)]
    const writers = [first, one.writer(), two.writer()]
    expect(new Set(writers).size).toBe(3)
    expect(writers).not.toContain(0)
    expect([one.canWrite(), two.canWrite()]).toEqual([true, true])
  })

  it("[DOCAWAY-002|test|two-windows-two-numbers] uses a number again only when nothing was typed under it", async () => {
    const room = newRoom(1)
    const { ana, computer } = await openedOnce(room)
    await ana.kill()
    const numbers = async () => (await computer.docs.all())[0]?.numbers ?? []
    const before = await numbers()
    expect(before).toHaveLength(UNUSED_NUMBERS)

    const reader = await openAway(room, computer)
    expect(await numbers()).not.toContain(reader.writer())
    reader.doc.leave()
    await reader.time.pass(60_000)
    expect([...(await numbers())].sort()).toEqual([...before].sort())

    const typist = await openAway(room, computer)
    const used = typist.writer()
    await typist.type(6)
    typist.doc.leave()
    await typist.time.pass(60_000)
    expect(await numbers()).not.toContain(used)
  })

  it("[DOCAWAY-004|test|a-late-answer] brings nothing back when it closes after another window deleted it", async () => {
    const room = newRoom(1)
    const { ana, computer } = await openedOnce(room)
    await ana.kill()
    const reader = await openAway(room, computer)
    const [record] = await computer.docs.all()
    expect(record).toBeDefined()
    if (record) await computer.docs.drop(record)
    reader.doc.leave()
    await reader.time.pass(60_000)
    expect(await computer.docs.all()).toEqual([])
  })

  it("[DOCAWAY-002|test|no-number-left] can only be read once every number is used", async () => {
    const room = newRoom(1)
    const { ana, computer } = await openedOnce(room)
    await ana.kill()
    for (let turn = 0; turn < UNUSED_NUMBERS; turn += 1) {
      const window = await openAway(room, computer)
      expect(window.canWrite()).toBe(true)
      await window.type(20 + turn)
      await window.kill()
    }
    const last = await openAway(room, computer)
    expect(last.canWrite()).toBe(false)
    expect(last.text()).toEqual([1, 20, 21, 22, 23])
    await last.wire.become("connected")
    expect(last.canWrite()).toBe(true)
  })

  it("[DOCAWAY-002|test|read-only-before] stays for reading for someone who could only read", async () => {
    const room = newRoom(1)
    room.canWrite = false
    const { ana, computer } = await openedOnce(room)
    await ana.kill()
    const again = await openAway(room, computer)
    expect(again.text()).toEqual([1])
    expect(again.canWrite()).toBe(false)
  })
})

describe("a document that may not be kept", () => {
  it.each([
    ["access ended", DocEndReason.AccessEnded],
    ["it was deleted", DocEndReason.Removed],
  ])(
    "[DOCAWAY-003|test|refused-while-open] deletes it here when %s",
    async (_, reason) => {
      const room = newRoom(1)
      const { ana, computer } = await openedOnce(room)
      expect(await copiesOf(computer)).toHaveLength(1)
      room.end(reason)
      await settle()
      await ana.time.pass(500)
      expect(await copiesOf(computer)).toEqual([])
      expect(await computer.docs.all()).toEqual([])
    },
  )

  it("[DOCAWAY-003|test|refused-while-open] deletes what it showed when the first join is refused", async () => {
    const room = newRoom(1)
    const { ana, computer } = await openedOnce(room)
    await ana.kill()
    room.desks = []
    const again = await openAway(room, computer)
    room.gone = DocErrorCode.ArtifactNotFound
    await again.wire.become("connected")
    expect(again.heard.at(-1)).toBe("ended no_access")
    expect(await copiesOf(computer)).toEqual([])
    expect(await computer.docs.all()).toEqual([])
  })

  it("[DOCAWAY-003|test|can-not-tell] keeps it when the gateway can't tell", async () => {
    const room = newRoom(1)
    const { ana, computer } = await openedOnce(room)
    await ana.kill()
    room.desks = []
    const again = await openAway(room, computer)
    room.next("join", "refuse", DocErrorCode.TemporarilyUnavailable)
    await again.wire.become("connected")
    expect(await copiesOf(computer)).toHaveLength(1)
  })
})

describe("the key", () => {
  it("[DOCAWAY-004|test|nothing-readable-on-disk] leaves nothing readable, and no key, on disk", async () => {
    const room = newRoom(1)
    const { computer } = await openedOnce(room)
    const key = String([...new TextEncoder().encode("Ana")])
    const { pieces } = await computer.store.look(place, key)
    expect(pieces?.map(({ sealed }) => [...sealed])).toEqual([[1 ^ 0xff]])
  })

  it("[DOCAWAY-004|test|no-keychain] keeps nothing without a keychain, and opens as before", async () => {
    const room = newRoom(1)
    const { ana, computer } = await openedOnce(room, newComputer())
    expect(ana.text()).toEqual([1])
    expect(await copiesOf(computer)).toEqual([])
  })

  it("[DOCAWAY-004|test|keychain-refuses] keeps nothing when the keychain doesn't take the key", async () => {
    const room = newRoom(1)
    const keys = { ...memoryKeys(), keep: async () => false }
    const computer = newComputer(memoryOutboxStore(), keys)
    const { ana } = await openedOnce(room, computer)
    expect(ana.text()).toEqual([1])
    expect(await copiesOf(computer)).toEqual([])
  })

  it("[DOCAWAY-004|test|somebody-else] shows another person nothing, and puts their key in its place", async () => {
    const room = newRoom(1)
    const { ana, computer } = await openedOnce(room)
    await ana.kill()
    room.desks = []
    const ben = await openAway(room, computer, room.client("Ben"))
    await ben.type(9)
    await ben.wire.become("connected")
    expect(ben.heard.at(-1)).toBe("ended failed")
    expect(room.log).toEqual([1])
    const next = await openWindow(room, "Ben", clock(), room.client("Ben"), computer)
    expect(next.text()).toEqual([1])
    expect(next.heard).toEqual(["joined", "together"])
  })
})

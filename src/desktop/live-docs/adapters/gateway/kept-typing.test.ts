import { DocEndReason, DocErrorCode } from "@nessa/client/internal"
import type { CopyStore, OutboxStore } from "@nessalabs/nessa-sync-web"
import { memoryOutboxStore } from "@nessalabs/nessa-sync-web/testing"
import { describe, expect, it, vi } from "vitest"
import { joinBytes } from "../../model/delivery"
import {
  clock,
  newComputer,
  newRoom,
  openWindow,
  partsOf,
  sendLeft,
  settle,
} from "../../testing/doc-window"
import { sendWhatIsLeft } from "./doc-session"

const at = { scope: "gateway", stream: "trip" }

async function awayWith(typed: number[], name = "Ana") {
  const room = newRoom(1)
  const computer = newComputer()
  const time = clock()
  const ana = await openWindow(room, name, time, room.client(name), computer)
  await ana.wire.become("reconnecting")
  room.desks = []
  for (const byte of typed) await ana.type(byte)
  return { room, computer, time, ana }
}

function pausedAt(method: "put" | "settle") {
  const store = memoryOutboxStore()
  let pause: Promise<void> | undefined
  let goOn = () => {}
  const paused: OutboxStore & CopyStore = {
    ...store,
    [method]: async (...asked: never[]) => {
      await pause
      return await (store[method] as (...asked: never[]) => Promise<unknown>)(...asked)
    },
  }
  return {
    store: paused,
    pause: () => {
      pause = new Promise((resolve) => (goOn = resolve))
    },
    goOn: () => goOn(),
  }
}

describe("typing that is kept on this computer", () => {
  it("[DOCWIRE-009|test|killed-while-away] sends it after a restart, once and in order, and clears it", async () => {
    const { room, computer, ana } = await awayWith([2, 3])
    await ana.kill()
    expect(room.log).toEqual([1])

    const later = await sendLeft(room, "Ana", computer)
    expect(room.log).toEqual([1, 2, 3])
    expect(later.isDone()).toBe(true)
    expect(room.desks).toEqual([])
    expect(await computer.store.left()).toEqual([])
    const { length } = room.calls
    await sendLeft(room, "Ana", computer)
    expect(room.calls.slice(length).some((call) => call.startsWith("change"))).toBe(false)
  })

  it("[DOCWIRE-009|test|sent-only-from-disk] sends a change only once it is on disk", async () => {
    const disk = pausedAt("put")
    const room = newRoom(1)
    const time = clock()
    const ana = await openWindow(
      room,
      "Ana",
      time,
      room.client("Ana"),
      newComputer(disk.store),
    )
    disk.pause()
    await ana.type(2)
    expect(room.log).toEqual([1])
    disk.goOn()
    await settle()
    expect(room.log).toEqual([1, 2])
  })

  it.each(["lose_answer", "none"] as const)(
    "[DOCWIRE-009|test|killed-after-the-save] counts a change once when the app dies before it is cleared (%s)",
    async (fault) => {
      const disk = pausedAt("settle")
      const room = newRoom(1)
      const computer = newComputer(disk.store)
      const ana = await openWindow(room, "Ana", clock(), room.client("Ana"), computer)
      disk.pause()
      if (fault === "lose_answer") room.next("change", "lose_answer")
      await ana.type(2)
      expect(room.log).toEqual([1, 2])
      await ana.kill()
      disk.goOn()
      room.desks = []
      await sendLeft(room, "Ana", computer)
      expect(room.log).toEqual([1, 2])
      expect(room.calls.filter((call) => call === "change 2").length).toBeGreaterThan(0)
    },
  )

  it("[DOCWIRE-009|test|killed-while-sending-what-was-left] goes on when the app dies again while it sends", async () => {
    const { room, computer, ana } = await awayWith([2, 3])
    await ana.kill()
    room.next("change", "fail")
    const second = await sendLeft(room, "Ana", computer)
    second.kill()
    await second.wire.become("closed")
    room.desks = []
    await sendLeft(room, "Ana", computer)
    expect(room.log).toEqual([1, 2, 3])
  })

  it("[DOCWIRE-009|test|left-while-away] saves it when the connection is back, also long after the document was closed", async () => {
    const { room, ana, time } = await awayWith([2])
    ana.doc.leave()
    for (let minute = 0; minute < 5; minute += 1) await time.pass(60_000)
    expect(ana.lost()).toEqual([])
    await ana.wire.become("connected")
    expect(room.log).toEqual([1, 2])
    expect(room.desks).toEqual([])
  })

  it("[DOCWIRE-009|test|two-windows] leaves a living window's typing to that window", async () => {
    const { room, computer, ana } = await awayWith([2])
    const other = await sendLeft(room, "Ana", computer)
    expect(other.isDone()).toBe(true)
    expect(room.log).toEqual([1])
    await ana.wire.become("connected")
    expect(room.log).toEqual([1, 2])
  })

  it("[DOCWIRE-009|test|one-window-takes-over] sends once what a killed window left when two others look", async () => {
    const { room, computer, ana } = await awayWith([2, 3])
    await ana.kill()
    await Promise.all([sendLeft(room, "Ana", computer), sendLeft(room, "Ana", computer)])
    expect(room.log).toEqual([1, 2, 3])
    expect(room.calls.filter((call) => call.startsWith("change"))).toEqual(["change 2,3"])
  })

  it("[DOCWIRE-009|test|opened-again] shows it in an open document as soon as it is sent", async () => {
    const { room, computer, ana } = await awayWith([2])
    await ana.kill()
    const time = clock()
    const again = await openWindow(room, "Ana", time, room.client("Ana"), computer)
    expect(again.text()).toEqual([1])
    await sendLeft(room, "Ana", computer)
    expect(again.text()).toEqual([1, 2])
  })

  it("[DOCWIRE-009|test|another-person] keeps it for the one who typed it when somebody else signs in", async () => {
    const { room, computer, ana } = await awayWith([2])
    await ana.kill()
    const ben = await sendLeft(room, "Ben", computer)
    expect(ben.isDone()).toBe(true)
    expect(ben.lost).toEqual([])
    expect(room.log).toEqual([1])
    await sendLeft(room, "Ana", computer)
    expect(room.log).toEqual([1, 2])
  })

  it("[DOCWIRE-009|test|signed-in-as-another] never sends one person's typing as another's", async () => {
    const { room, computer, ana } = await awayWith([2])
    const { personKey } = room.client("Ben")
    ana.client.personKey = personKey
    await ana.reconnectAnew()
    expect(room.log).toEqual([1])
    expect(ana.heard.at(-1)).toBe("ended failed")
    expect(ana.lost()).toEqual([])
    await sendLeft(room, "Ana", computer)
    expect(room.log).toEqual([1, 2])
  })

  it("[DOCWIRE-009|test|signed-in-as-another-without-a-disk] never sends one person's typing as another's when the disk fails too", async () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {})
    const store = memoryOutboxStore()
    const broken = async () => Promise.reject(new Error("no disk"))
    const room = newRoom(1)
    const ana = await openWindow(
      room,
      "Ana",
      clock(),
      room.client("Ana"),
      newComputer({ ...store, pass: broken, put: broken }),
    )
    await ana.wire.become("reconnecting")
    await ana.type(2)
    ana.client.personKey = room.client("Ben").personKey
    await ana.reconnectAnew()
    expect(room.log).toEqual([1])
    expect(ana.heard.at(-1)).toBe("ended failed")
    expect(ana.words()).toEqual(["2"])
    error.mockRestore()
  })

  it("[DOCWIRE-009|test|signed-in-as-another-same-connection] asks who it is each time the same connection comes back", async () => {
    const { room, computer, ana } = await awayWith([2])
    ana.client.personKey = room.client("Ben").personKey
    await ana.wire.become("connected")
    expect(room.log).toEqual([1])
    expect(room.calls).not.toContain("change 2")
    expect(ana.heard.at(-1)).toBe("ended failed")
    await sendLeft(room, "Ana", computer)
    expect(room.log).toEqual([1, 2])
  })

  it("[DOCWIRE-009|test|disk-recovers] keeps typing on disk once a disk that failed works again", async () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {})
    const store = memoryOutboxStore()
    let isBroken = true
    const pass: OutboxStore["pass"] = async (scope) => {
      if (isBroken) throw new Error("no disk")
      return store.pass(scope)
    }
    const room = newRoom(1)
    const time = clock()
    const computer = newComputer({ ...store, pass })
    const ana = await openWindow(room, "Ana", time, room.client("Ana"), computer)
    await ana.type(2)
    expect(room.log).toEqual([1, 2])
    await time.pass(1_000)
    await ana.wire.become("reconnecting")
    room.desks = []
    await ana.type(3)
    isBroken = false
    await time.pass(2_000)
    await ana.type(4)
    await ana.kill()
    await sendLeft(room, "Ana", computer)
    expect(room.log).toEqual([1, 2, 3, 4])
    error.mockRestore()
  })

  it("[DOCWIRE-009|test|key-later] asks for the key again when it isn't given at first", async () => {
    const { room, computer, ana, time } = await awayWith([2])
    await ana.kill()
    room.next("personKey", "refuse")
    room.next("personKey", "fail")
    await sendLeft(room, "Ana", computer, time)
    expect(room.log).toEqual([1])
    await time.pass(1_000)
    expect(room.log).toEqual([1, 2])
  })

  it("[DOCWIRE-009|test|nothing-readable-on-disk] writes nothing that can be read", async () => {
    const { computer } = await awayWith([2])
    const { kept } = await computer.store.read(
      at,
      String([...new TextEncoder().encode("Ana")]),
    )
    expect(kept.map(({ sealed }) => [...sealed])).toEqual([[0xff ^ 2]])
  })

  it("[DOCWIRE-009|test|disk-fails] saves typing also when the disk fails, and says so when it is lost", async () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {})
    const store = memoryOutboxStore()
    const broken = async () => Promise.reject(new Error("no disk"))
    const room = newRoom(1)
    const time = clock()
    const ana = await openWindow(
      room,
      "Ana",
      time,
      room.client("Ana"),
      newComputer({ ...store, pass: broken, put: broken }),
    )
    await ana.type(2)
    expect(room.log).toEqual([1, 2])
    await ana.wire.become("reconnecting")
    await ana.type(3)
    ana.doc.leave()
    await time.pass(30_000)
    expect(ana.lost()).toEqual(["unreachable"])
    expect(ana.words()).toEqual(["3"])
    error.mockRestore()
  })
})

it("[DOCWIRE-009|test|gateway-removed] closes what opens only after it stopped", async () => {
  const { boxes } = newComputer().start(clock().after)
  const box = await boxes.open(at)
  const close = vi.spyOn(box, "close")
  let removed = () => {}
  let open = (_: typeof box) => {}
  let isDone = false
  const docs = newRoom(1).client("Ana")
  const time = clock()
  void sendWhatIsLeft({
    place: { scope: "gateway", stream: "trip" },
    link: {
      follow: (listener, whenRemoved) => {
        listener(docs)
        removed = whenRemoved ?? removed
        return () => {}
      },
    },
    after: time.after,
    merge: joinBytes,
    notSaved: async () => {},
    ...partsOf(boxes),
    outbox: () => new Promise((resolve) => (open = resolve)),
  }).then(() => (isDone = true))
  await settle()
  removed()
  await settle()
  expect(isDone).toBe(false)
  open(box)
  await settle()
  expect(close).toHaveBeenCalledTimes(1)
  expect(isDone).toBe(true)
  expect(time.waiting()).toBe(0)
})

describe("typing that can't be saved", () => {
  it.each([
    ["deleted or closed to the person", DocErrorCode.ArtifactNotFound, "no_access"],
    ["read only", DocErrorCode.ReadOnly, "read_only"],
  ])(
    "[DOCWIRE-010|test|gone-meanwhile] shows the words when the document is %s after a restart",
    async (_, code, reason) => {
      const { room, computer, ana } = await awayWith([2, 3])
      await ana.kill()
      if (reason === "no_access") room.gone = code
      else room.next("change", "refuse", code)
      const later = await sendLeft(room, "Ana", computer)
      expect(later.lost).toMatchObject([{ reason, words: "2 3" }])
      expect(room.log).toEqual([1])
      expect(later.isDone()).toBe(true)
      await later.close()
      expect(await computer.store.left()).toEqual([])
    },
  )

  it("[DOCWIRE-010|test|not-seen-yet] shows it again after a restart until it was closed", async () => {
    const { room, computer, ana } = await awayWith([2])
    await ana.kill()
    room.gone = DocErrorCode.ArtifactNotFound
    const second = await sendLeft(room, "Ana", computer)
    expect(second.lost.length).toBe(1)
    second.kill()
    const third = await sendLeft(room, "Ana", computer)
    expect(third.lost).toMatchObject([{ reason: "no_access", words: "2" }])
    await third.close()
    third.kill()
    expect((await sendLeft(room, "Ana", computer)).lost).toEqual([])
  })

  it("[DOCWIRE-010|test|words-unreadable] says why when the words can't be read, and keeps them for the next start", async () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {})
    const { room, computer, ana } = await awayWith([2])
    await ana.kill()
    room.gone = DocErrorCode.ArtifactNotFound
    const second = await sendLeft(room, "Ana", computer, clock(), () => {
      throw new Error("not loaded")
    })
    expect(second.lost).toMatchObject([{ reason: "no_access", words: "" }])
    await second.close()
    second.kill()
    const third = await sendLeft(room, "Ana", computer)
    expect(third.lost).toMatchObject([{ reason: "no_access", words: "2" }])
    error.mockRestore()
  })

  it("[DOCWIRE-010|test|sends-while-shown] sends what another window left while the notice is still open", async () => {
    const { room, computer, ana } = await awayWith([2])
    await ana.kill()
    room.next("change", "refuse", DocErrorCode.ReadOnly)
    const shown = await sendLeft(room, "Ana", computer)
    expect(shown.lost).toMatchObject([{ reason: "read_only", words: "2" }])
    expect(shown.isDone()).toBe(true)
    const other = await openWindow(room, "Ana", clock(), room.client("Ana"), computer)
    await other.wire.become("reconnecting")
    room.desks = []
    await other.type(3)
    await other.kill()
    await sendLeft(room, "Ana", computer)
    expect(room.log).toEqual([1, 3])
  })

  it("[DOCWIRE-010|test|access-ends-while-typing] shows the words in the window where they were typed", async () => {
    const room = newRoom(1)
    const computer = newComputer()
    const ana = await openWindow(room, "Ana", clock(), room.client("Ana"), computer)
    room.next("change", "fail")
    ana.doc.change(Uint8Array.of(2))
    room.end(DocEndReason.Removed)
    room.gone = DocErrorCode.ArtifactNotFound
    await settle()
    expect(ana.lost()).toEqual(["deleted"])
    expect(ana.words()).toEqual(["2"])
    await ana.close()
    expect(await computer.store.left()).toEqual([])
  })
})

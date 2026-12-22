import {
  DocEndReason,
  DocErrorCode,
  type ConnectionState,
  type DocsApi,
} from "@nessa/client"
import { describe, expect, it, vi } from "vitest"
import type { DocConnection } from "../../application/ports"
import { joinBytes } from "../../model/delivery"
import type { DocPerson, NotSaved } from "../../model/doc"
import { DocsRoom, refused, unanswered } from "../../testing/docs-room"
import { gatewayDocLink } from "./doc-link"
import { gatewayDocSession } from "./doc-session"

const settle = async () => {
  for (let turn = 0; turn < 60; turn += 1) await Promise.resolve()
}

function clock() {
  let waiting: { at: number; run: () => void }[] = []
  let now = 0
  return {
    after: (ms: number, run: () => void) => {
      const one = { at: now + ms, run }
      waiting.push(one)
      return () => {
        waiting = waiting.filter((other) => other !== one)
      }
    },
    pass: async (ms: number) => {
      now += ms
      const due = waiting.filter(({ at }) => at <= now)
      waiting = waiting.filter(({ at }) => at > now)
      due.forEach(({ run }) => run())
      await settle()
    },
    waiting: () => waiting.length,
  }
}

type Clock = ReturnType<typeof clock>

function connection(docs: DocsApi) {
  let state: ConnectionState = { status: "connected" }
  const handlers = new Set<(state: ConnectionState) => void>()
  return {
    client: {
      docs,
      get connectionState() {
        return state
      },
      onConnectionStateChange: (handler: (state: ConnectionState) => void) => {
        handlers.add(handler)
        return () => handlers.delete(handler)
      },
    },
    become: async (next: ConnectionState["status"]) => {
      state = { status: next } as ConnectionState
      ;[...handlers].forEach((handler) => handler(state))
      await settle()
    },
    followed: () => handlers.size,
  }
}

async function openWindow(
  room: DocsRoom,
  name: string,
  time: Clock = clock(),
  client = room.client(name),
) {
  const wire = connection(client)
  const text = new Set<number>()
  const heard: string[] = []
  const lost: NotSaved[] = []
  const failing = new Set<string>()
  const mayFail = (what: string) => {
    if (failing.delete(what)) throw new Error(what)
  }
  let notLive = 0
  let people: readonly DocPerson[] = []
  let writer: number | undefined
  const session = gatewayDocSession({
    artifactId: "trip",
    link: gatewayDocLink({
      connected: async () => wire.client,
      after: time.after,
      retryMs: 100,
    }),
    after: time.after,
    merge: (updates) => {
      mayFail("merge")
      return joinBytes(updates)
    },
    notSaved: (reason) => {
      lost.push(reason)
      mayFail("notSaved")
    },
    notLive: () => {
      notLive += 1
    },
  })
  const doc: DocConnection = session.open({
    have: () => {
      mayFail("have")
      return writer === undefined ? undefined : Uint8Array.from(text)
    },
    joined: (joined) => {
      if (joined.startOver) text.clear()
      writer = joined.writer
      joined.update.forEach((byte) => text.add(byte))
      heard.push(joined.startOver ? "start over" : "joined")
    },
    changed: (update) => update.forEach((byte) => text.add(byte)),
    people: (next) => {
      people = next
    },
    access: (canWrite) => heard.push(canWrite ? "can write" : "can read"),
    status: (status) => heard.push(status),
    ended: (reason) => heard.push(`ended ${reason}`),
  })
  await settle()
  return {
    wire,
    time,
    doc,
    heard,
    lost,
    failing,
    notLive: () => notLive,
    people: () => people,
    writer: () => writer,
    text: () => [...text].sort(),
    type: async (byte: number) => {
      text.add(byte)
      doc.change(Uint8Array.of(byte))
      await settle()
    },
  }
}

const room = (...log: number[]) => {
  const made = new DocsRoom()
  made.log.push(...log)
  return made
}

describe("a document over the gateway", () => {
  it("[DOCWIRE-007|test|two-windows] shows each window what the other types", async () => {
    const docs = room(1)
    const ana = await openWindow(docs, "Ana")
    const ben = await openWindow(docs, "Ben")
    await ana.type(2)
    await ben.type(3)
    expect(ana.text()).toEqual([1, 2, 3])
    expect(ben.text()).toEqual([1, 2, 3])
    expect(docs.log).toEqual([1, 2, 3])
    expect(ana.heard).toEqual(["joined", "together"])
  })

  it.each(["lose_answer", "fail", "refuse"] as const)(
    "[DOCWIRE-001|test|a-save-that-fails] keeps typing once when a save meets %s",
    async (fault) => {
      const docs = room(1)
      const ana = await openWindow(docs, "Ana")
      docs.next("change", fault)
      await ana.type(2)
      await ana.type(3)
      await ana.time.pass(1_000)
      expect(docs.log).toEqual([1, 2, 3])
      expect(ana.heard).toEqual(["joined", "together", "away", "joined", "together"])
      expect(ana.lost).toEqual([])
    },
  )

  it("[DOCWIRE-001|test|typed-while-away] saves what was typed while the connection was gone", async () => {
    const docs = room(1)
    const ana = await openWindow(docs, "Ana")
    docs.end(DocEndReason.Reload)
    await ana.wire.become("reconnecting")
    docs.desks = []
    await ana.type(2)
    await ana.type(3)
    docs.add(4)
    expect(docs.log).toEqual([1, 4])
    await ana.wire.become("connected")
    expect(docs.log).toEqual([1, 4, 2, 3])
    expect(ana.text()).toEqual([1, 2, 3, 4])
    expect(docs.calls).toContain("change 2,3")
    expect(docs.calls).toContain("join having 1,2,3")
  })

  it.each([
    [DocErrorCode.TooLarge, "too_large"],
    [DocErrorCode.InvalidChange, "rejected"],
  ])("[DOCWIRE-003|test|refused-for-good] starts over after %s", async (code, reason) => {
    const docs = room(1)
    const ana = await openWindow(docs, "Ana")
    docs.next("change", "refuse", code)
    await ana.type(2)
    await settle()
    expect(ana.lost).toEqual([reason])
    expect(ana.text()).toEqual([1])
    expect(ana.heard.slice(-2)).toEqual(["start over", "together"])
    await ana.type(3)
    expect(docs.log).toEqual([1, 3])
  })

  it.each([
    [DocErrorCode.ArtifactNotFound, "ended no_access"],
    [DocErrorCode.NotADocument, "ended failed"],
    [DocErrorCode.NotAvailableYet, "ended failed"],
  ])("[DOCWIRE-005|test|no-such-document] ends on %s", async (code, said) => {
    const docs = room(1)
    docs.gone = code
    const ana = await openWindow(docs, "Ana")
    expect(ana.heard).toEqual([said])
    expect(ana.time.waiting()).toBe(0)
    expect(ana.wire.followed()).toBe(0)
  })

  it("[LIVEUI-001|test|no-answer] says once that a document isn't live when its first join takes too long", async () => {
    const docs = room(1)
    const time = clock()
    const client = docs.client("Ana")
    const { join } = client
    let full = true
    client.join = (...asked) =>
      full ? Promise.reject(refused(DocErrorCode.LiveFull)) : join(...asked)
    const ana = await openWindow(docs, "Ana", time, client)
    for (let second = 0; second < 9; second += 1) await time.pass(1_000)
    expect(ana.notLive()).toBe(0)
    await time.pass(1_000)
    expect(ana.notLive()).toBe(1)
    full = false
    await time.pass(60_000)
    expect(ana.heard).toContain("joined")
    ana.doc.leave()
    await settle()
    expect(ana.notLive()).toBe(1)
    expect(docs.desks).toEqual([])
  })

  it.each([
    ["while the first join is read", "state"],
    ["while the connection is lost", "gone"],
  ])(
    "[LIVEUI-006|test|access-ends-while-opening] ends, and is not told as never live, when access ends %s",
    async (_, how) => {
      const docs = room(1)
      const time = clock()
      const client = docs.client("Ana")
      const { state } = client
      let read = () => {}
      client.state = vi.fn(state).mockImplementationOnce(
        () =>
          new Promise((_, fail) => {
            read = () =>
              fail(how === "state" ? refused(DocErrorCode.LiveEnded) : unanswered())
          }),
      )
      const ana = await openWindow(docs, "Ana", time, client)
      docs.gone = DocErrorCode.ArtifactNotFound
      docs.desks = []
      if (how === "gone") await ana.wire.become("reconnecting")
      read()
      await settle()
      if (how === "gone") await ana.wire.become("connected")
      await time.pass(1_000)
      expect(ana.heard.at(-1)).toBe("ended no_access")
      expect(ana.notLive()).toBe(0)
    },
  )

  it("[LIVEUI-001|test|one-wait] waits ten seconds in all, however often the view opens it again", async () => {
    const docs = room(1)
    const time = clock()
    const client = docs.client("Ana")
    client.join = () => Promise.reject(refused(DocErrorCode.LiveFull))
    const notLive = vi.fn()
    const session = gatewayDocSession({
      artifactId: "trip",
      link: { follow: (listener) => (listener(client), () => {}) },
      after: time.after,
      merge: joinBytes,
      notSaved: vi.fn(),
      notLive,
    })
    const open = () =>
      session.open({
        have: () => undefined,
        joined: vi.fn(),
        changed: vi.fn(),
        people: vi.fn(),
        access: vi.fn(),
        status: vi.fn(),
        ended: vi.fn(),
      })
    let doc = open()
    for (let second = 0; second < 10; second += 1) {
      expect(notLive).not.toHaveBeenCalled()
      doc.leave()
      doc = open()
      await time.pass(1_000)
    }
    expect(notLive).toHaveBeenCalledTimes(1)
  })

  it("[LIVEUI-001|test|joined-in-time] never says that a joined document isn't live", async () => {
    const docs = room(1)
    const ana = await openWindow(docs, "Ana")
    await ana.time.pass(60_000)
    docs.end(DocEndReason.AccessEnded)
    await settle()
    expect(ana.heard.at(-1)).toBe("ended no_access")
    expect(ana.notLive()).toBe(0)
  })

  it.each(["join", "state"])(
    "[DOCWIRE-005|test|asks-again] asks again when %s is not answered",
    async (method) => {
      const docs = room(1)
      docs.next(method, "fail")
      docs.next(method, "refuse")
      const ana = await openWindow(docs, "Ana")
      expect(ana.heard).toEqual([])
      await ana.time.pass(500)
      expect(ana.heard).toEqual(["joined", "together"])
      expect(docs.desks.length).toBe(1)
    },
  )

  it.each([
    [DocEndReason.AccessEnded, "ended no_access"],
    [DocEndReason.Removed, "ended deleted"],
  ])(
    "[DOCWIRE-006|test|nothing-after-the-end] says nothing after %s",
    async (why, said) => {
      const docs = room(1)
      const ana = await openWindow(docs, "Ana")
      const { length } = docs.calls
      docs.end(why)
      await ana.type(2)
      ana.doc.presence(Uint8Array.of(1))
      ana.doc.leave()
      await settle()
      expect(ana.heard.at(-1)).toBe(said)
      expect(
        docs.calls.slice(length).filter((call) => !call.startsWith("leave")),
      ).toEqual([])
      expect(ana.time.waiting()).toBe(0)
    },
  )

  it.each([DocEndReason.Behind, DocEndReason.Reload])(
    "[DOCWIRE-005|test|told-to-join-again] joins again after %s, as a new writer",
    async (why) => {
      const docs = room(1)
      const ana = await openWindow(docs, "Ana")
      const before = ana.writer()
      docs.end(why)
      docs.add(2)
      await settle()
      expect(ana.text()).toEqual([1, 2])
      expect(ana.writer()).not.toBe(before)
    },
  )

  it("[DOCWIRE-006|test|leaving-right-after-typing] saves the last typing, then leaves", async () => {
    const docs = room(1)
    const ana = await openWindow(docs, "Ana")
    ana.doc.change(Uint8Array.of(2))
    ana.doc.change(Uint8Array.of(3))
    ana.doc.leave()
    ana.doc.change(Uint8Array.of(4))
    await settle()
    expect(docs.log).toEqual([1, 2, 3])
    expect(docs.desks).toEqual([])
    expect(ana.time.waiting()).toBe(0)
    expect(ana.wire.followed()).toBe(0)
    expect(ana.lost).toEqual([])
  })

  it("[DOCWIRE-006|test|closed-before-it-opened] leaves a document that opens too late", async () => {
    const docs = room(1)
    const wire = connection(docs.client("Ana"))
    const doc = gatewayDocSession({
      artifactId: "trip",
      link: {
        follow: (listener) => {
          listener(wire.client.docs)
          return () => {}
        },
      },
      after: clock().after,
      merge: joinBytes,
      notSaved: vi.fn(),
    }).open({
      have: () => undefined,
      joined: vi.fn(),
      changed: vi.fn(),
      people: vi.fn(),
      access: vi.fn(),
      status: vi.fn(),
      ended: vi.fn(),
    })
    doc.leave()
    await settle()
    expect(docs.desks).toEqual([])
  })

  it("[DOCWIRE-008|test|who-is-here] tells who is here, where they are, and that they left", async () => {
    const docs = room(1)
    const ana = await openWindow(docs, "Ana")
    const ben = await openWindow(docs, "Ben")
    const twice = await openWindow(docs, "Ben")
    expect(ana.people().map(({ id }) => id)).toEqual(["person:Ben", "person:Ben"])
    expect(new Set(ana.people().map(({ key }) => key)).size).toBe(2)
    ben.doc.presence(Uint8Array.of(7))
    await settle()
    expect(ana.people().map(({ at }) => at && [...at])).toEqual([[7], undefined])
    ben.doc.presence(null)
    twice.doc.leave()
    await settle()
    expect(ana.people()).toEqual([
      { key: "2", id: "person:Ben", name: "Ben", kind: "person" },
    ])
    await ana.wire.become("reconnecting")
    expect(ana.people()).toEqual([])
  })

  it("[DOCWIRE-008|test|newest-caret] sends the newest caret only, one at a time", async () => {
    const docs = room(1)
    const ana = await openWindow(docs, "Ana")
    for (const at of [1, 2, 3, 4]) ana.doc.presence(Uint8Array.of(at))
    await settle()
    const carets = docs.calls.filter((call) => call.startsWith("presence"))
    expect(carets).toEqual(["presence 1", "presence 4"])
  })

  it("[DOCWIRE-008|test|a-caret-from-before] drops a caret that waited when the document was joined again", async () => {
    const docs = room(1)
    const client = docs.client("Ana")
    const { presence } = client
    let answer = () => {}
    client.presence = vi
      .fn(presence)
      .mockImplementationOnce(() => new Promise<void>((done) => void (answer = done)))
    const ana = await openWindow(docs, "Ana", clock(), client)
    ana.doc.presence(Uint8Array.of(1))
    ana.doc.presence(Uint8Array.of(2))
    docs.end(DocEndReason.Reload)
    await settle()
    await ana.time.pass(1_000)
    expect(ana.heard.at(-1)).toBe("together")
    answer()
    await settle()
    expect(client.presence).toHaveBeenCalledTimes(1)
    ana.doc.presence(Uint8Array.of(3))
    await settle()
    expect(docs.calls.filter((call) => call.startsWith("presence"))).toEqual([
      "presence 3",
    ])
  })

  it("[DOCWIRE-005|test|a-listener-that-fails] goes on when a listener fails", async () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {})
    const docs = room(1)
    const ana = await openWindow(docs, "Ana")
    ana.failing.add("notSaved")
    docs.next("change", "refuse", DocErrorCode.TooLarge)
    await ana.type(2)
    await ana.type(3)
    expect(error).toHaveBeenCalledTimes(1)
    expect(docs.log).toEqual([1, 3])
    error.mockRestore()
  })

  it("[DOCWIRE-005|test|a-listener-that-fails] asks for the whole document when what it has can't be read", async () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {})
    const docs = room(1)
    const ana = await openWindow(docs, "Ana")
    ana.failing.add("have")
    docs.end(DocEndReason.Reload)
    await settle()
    expect(docs.calls.at(-1)).toBe("join")
    expect(ana.heard.slice(-2)).toEqual(["joined", "together"])
    expect(error).toHaveBeenCalledTimes(1)
    error.mockRestore()
  })

  it.each([
    ["refuse", 5],
    ["fail", 1],
  ] as const)(
    "[DOCWIRE-006|test|gives-up-leaving] stops asking to leave when each one meets %s",
    async (fault, times) => {
      const docs = room(1)
      const client = docs.client("Ana")
      const leave = vi.spyOn(client, "leave")
      const ana = await openWindow(docs, "Ana", clock(), client)
      for (let time = 0; time < 9; time += 1) docs.next("leave", fault)
      ana.doc.leave()
      for (let second = 0; second < 20; second += 1) await ana.time.pass(1_000)
      expect(leave).toHaveBeenCalledTimes(times)
    },
  )

  it("[DOCWIRE-002|test|can-not-merge] sends the changes one by one when they can't be merged", async () => {
    const docs = room(1)
    const ana = await openWindow(docs, "Ana")
    ana.failing.add("merge")
    ana.doc.change(Uint8Array.of(2))
    ana.doc.change(Uint8Array.of(3))
    ana.doc.change(Uint8Array.of(4))
    await settle()
    expect(docs.log).toEqual([1, 2, 3, 4])
    expect(docs.calls.filter((call) => call.startsWith("change"))).toEqual([
      "change 2",
      "change 3",
      "change 4",
    ])
  })

  it("[DOCWIRE-006|test|leaves-when-busy] asks again when the gateway is too busy to be left", async () => {
    const docs = room(1)
    const ana = await openWindow(docs, "Ana")
    docs.next("leave", "refuse")
    ana.doc.leave()
    await settle()
    expect(docs.desks.length).toBe(1)
    await ana.time.pass(1_000)
    expect(docs.desks).toEqual([])
    expect(ana.time.waiting()).toBe(0)
  })

  it("[DOCWIRE-005|test|unreadable] joins again after something it can't read", async () => {
    const docs = room(1)
    const ana = await openWindow(docs, "Ana")
    docs.unreadable()
    await settle()
    expect(ana.heard.slice(-3)).toEqual(["away", "joined", "together"])
  })

  it("[DOCWIRE-001|test|another-connection] goes on over a new connection when one is closed", async () => {
    const docs = room(1)
    const time = clock()
    const first = connection(docs.client("Ana"))
    const second = connection(docs.client("Ana"))
    let connects = 0
    const shown: (DocsApi | undefined)[] = []
    const stop = gatewayDocLink({
      connected: async () => {
        connects += 1
        if (connects === 2) throw new Error("Not there yet")
        return connects === 1 ? first.client : second.client
      },
      after: time.after,
      retryMs: 100,
    }).follow((docs) => shown.push(docs))
    await settle()
    await first.become("closed")
    expect(first.followed()).toBe(0)
    await time.pass(100)
    await time.pass(100)
    expect(shown).toEqual([first.client.docs, undefined, second.client.docs])
    stop()
    expect(second.followed()).toBe(0)
    expect(time.waiting()).toBe(0)
  })
})

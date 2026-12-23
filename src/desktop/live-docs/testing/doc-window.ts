import type { ConnectionState, DocsApi } from "@nessa/client"
import {
  outboxes,
  type Lock,
  type Outboxes,
  type OutboxStore,
} from "@nessalabs/nessa-sync-web"
import { memoryMakers, memoryOutboxStore } from "@nessalabs/nessa-sync-web/testing"
import { gatewayDocLink } from "../adapters/gateway/doc-link"
import { gatewayDocSession, sendWhatIsLeft } from "../adapters/gateway/doc-session"
import type { DocConnection, Lost } from "../application/ports"
import { joinBytes } from "../model/delivery"
import type { DocPerson } from "../model/doc"
import { DocsRoom } from "./docs-room"

const never = new Promise<never>(() => {})

export function newComputer(store: OutboxStore = memoryOutboxStore()) {
  const makers = memoryMakers()
  return {
    store,
    start: (after: Clock["after"]) => {
      let isDead = false
      const leaving = new Set<() => void>()
      const alive = <T>(run: () => Promise<T>) => (isDead ? never : run())
      const boxes = outboxes({
        after,
        makers: {
          here: async (maker) => {
            const leave = await makers.here(maker)
            leaving.add(leave)
            return leave
          },
          gone: (names) => makers.gone(names),
        },
        store: {
          pass: (scope) => alive(() => store.pass(scope)),
          read: (...asked) => alive(() => store.read(...asked)),
          take: (...asked) => alive(() => store.take(...asked)),
          put: (...asked) => alive(() => store.put(...asked)),
          settle: (...asked) => alive(() => store.settle(...asked)),
          left: () => alive(() => store.left()),
          forget: (scope) => alive(() => store.forget(scope)),
        },
      })
      return {
        boxes,
        kill: () => {
          isDead = true
          leaving.forEach((leave) => leave())
        },
      }
    },
  }
}

const flipped = (bytes: Uint8Array) => bytes.map((byte) => byte ^ 0xff)

const lockOf = async (secret: Uint8Array): Promise<Lock> => ({
  key: [...secret].join(),
  seal: async (plain) => flipped(plain),
  open: async (sealed) => flipped(sealed),
})

const place = { scope: "gateway", stream: "trip" }

const readBytes = (updates: Uint8Array[]): string =>
  updates.flatMap((one) => [...one]).join(" ")

export const partsOf = (boxes: Outboxes) => ({
  outbox: () => boxes.open(place),
  lockOf,
  words: readBytes,
})

export const settle = async () => {
  for (let turn = 0; turn < 300; turn += 1) await Promise.resolve()
}

export function clock() {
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

export type Clock = ReturnType<typeof clock>

export function connection(docs: DocsApi) {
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

export async function openWindow(
  room: DocsRoom,
  name: string,
  time: Clock = clock(),
  client = room.client(name),
  computer = newComputer(),
) {
  const { boxes, kill } = computer.start(time.after)
  const wire = connection(client)
  const wires = [wire]
  const text = new Set<number>()
  const heard: string[] = []
  const lost: Lost[] = []
  let seen: (() => void)[] = []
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
      connected: async () => (wires.at(-1) ?? wire).client,
      after: time.after,
      retryMs: 100,
    }),
    after: time.after,
    merge: (updates) => {
      mayFail("merge")
      return joinBytes(updates)
    },
    notSaved: async (one) => {
      lost.push(one)
      mayFail("notSaved")
      await new Promise<void>((resolve) => seen.push(resolve))
    },
    ...partsOf(boxes),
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
    lost: () => lost.map(({ reason }) => reason),
    words: () => lost.map(({ words }) => words),
    close: async () => {
      seen.forEach((resolve) => resolve())
      seen = []
      await settle()
    },
    client,
    reconnectAnew: async () => {
      const next = connection({ ...client })
      wires.push(next)
      await wire.become("closed")
      await time.pass(100)
    },
    boxes,
    kill: async () => {
      kill()
      await wire.become("closed")
    },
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

export async function sendLeft(
  room: DocsRoom,
  name: string,
  computer: ReturnType<typeof newComputer>,
  time: Clock = clock(),
  words = readBytes,
) {
  const wire = connection(room.client(name))
  const { boxes, kill } = computer.start(time.after)
  const lost: Lost[] = []
  let isDone = false
  let seen = () => {}
  void sendWhatIsLeft({
    artifactId: "trip",
    link: gatewayDocLink({
      connected: async () => wire.client,
      after: time.after,
      retryMs: 100,
    }),
    after: time.after,
    merge: joinBytes,
    notSaved: (one) => {
      lost.push(one)
      return new Promise((resolve) => (seen = resolve))
    },
    ...partsOf(boxes),
    words,
  }).then(() => (isDone = true))
  await settle()
  return {
    wire,
    kill,
    boxes,
    lost,
    isDone: () => isDone,
    close: async () => {
      seen()
      await settle()
    },
  }
}

export const newRoom = (...log: number[]) => {
  const made = new DocsRoom()
  made.log.push(...log)
  return made
}

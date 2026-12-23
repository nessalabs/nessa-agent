import type { ConnectionState } from "@nessa/client/internal"
import {
  copies,
  outboxes,
  type CopyStore,
  type Lock,
  type Outboxes,
  type OutboxStore,
} from "@nessalabs/nessa-sync-web"
import { memoryMakers, memoryOutboxStore } from "@nessalabs/nessa-sync-web/testing"
import { changedRecord, mayWrite, withoutNumber } from "../adapters/storage/kept-docs"
import type {
  KeptAt,
  KeptChange,
  KeptDocsStore,
  KeptRecord,
  Keeping,
  PersonKeys,
} from "../application/kept"
import { gatewayDocLink } from "../adapters/gateway/doc-link"
import type { GatewayDocs } from "../adapters/gateway/gateway-docs"
import { gatewayDocSession, sendWhatIsLeft } from "../adapters/gateway/doc-session"
import type { DocConnection, Lost } from "../application/ports"
import { joinBytes } from "../model/delivery"
import type { DocPerson } from "../model/doc"
import { DocsRoom } from "./docs-room"

const never = new Promise<never>(() => {})

export function memoryKeptDocs(): KeptDocsStore {
  const all = new Map<string, KeptRecord>()
  const nameOf = (at: { scope: string; stream: string; key: string }) =>
    JSON.stringify([at.scope, at.stream, at.key])
  const gateways = new Map<string, boolean>()
  const write = async (at: KeptAt, change: KeptChange, creates: boolean) => {
    const before = all.get(nameOf(at))
    if (!mayWrite(before, creates, gateways.get(at.scope) ?? false)) return undefined
    const next = changedRecord(at, before, change)
    all.set(nameOf(at), next)
    return next
  }
  return {
    all: async () => [...all.values()],
    add: (at, change) => write(at, change, true),
    update: (at, change) => write(at, change, false),
    takeNumber: async (at) => {
      const found = all.get(nameOf(at))
      if (found === undefined) return { canWrite: false }
      const [rest, number] = withoutNumber(found)
      all.set(nameOf(at), rest)
      return { canWrite: rest.canWrite, ...(number === undefined ? {} : { number }) }
    },
    drop: async (at) => void all.delete(nameOf(at)),
    keepsKey: async (scope) => {
      if (!gateways.has(scope)) gateways.set(scope, false)
      return gateways.get(scope) === false
    },
    gateways: async () =>
      [...gateways].map(([scope, isForgotten]) => ({ scope, isForgotten })),
    forget: async (scope) => {
      gateways.set(scope, true)
      for (const [name, one] of all) if (one.scope === scope) all.delete(name)
    },
    forgot: async (scope) => void gateways.delete(scope),
  }
}

export function memoryKeys(): PersonKeys & { readonly held: Map<string, Uint8Array> } {
  const held = new Map<string, Uint8Array>()
  return {
    held,
    read: async (gateway) => held.get(gateway),
    keep: async (gateway, key) => {
      held.set(gateway, key)
      return true
    },
    forget: async (gateway) => void held.delete(gateway),
  }
}

export function newComputer(
  store: OutboxStore & CopyStore = memoryOutboxStore(),
  keys?: PersonKeys,
) {
  const makers = memoryMakers()
  const docs = memoryKeptDocs()
  return {
    store,
    docs,
    keys,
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
      const keeping: Keeping | undefined = keys && {
        keys,
        docs,
        merge: async () => (pieces) => joinBytes(pieces),
        copies: copies({
          after,
          store: {
            look: (...asked) => alive(() => store.look(...asked)),
            begin: (...asked) => alive(() => store.begin(...asked)),
            keep: (...asked) => alive(() => store.keep(...asked)),
            drop: (...asked) => alive(() => store.drop(...asked)),
            copies: () => alive(() => store.copies()),
          },
        }),
      }
      return {
        boxes,
        keeping,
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

export function connection(docs: GatewayDocs) {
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
  isAway = false,
) {
  const { boxes, keeping, kill } = computer.start(time.after)
  const wire = connection(client)
  if (isAway) await wire.become("reconnecting")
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
  let canWrite = false
  const session = gatewayDocSession({
    place,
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
    ...(keeping ? { keeping } : {}),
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
      canWrite = joined.canWrite
      joined.update.forEach((byte) => text.add(byte))
      heard.push(joined.startOver ? "start over" : "joined")
    },
    changed: (update) => update.forEach((byte) => text.add(byte)),
    people: (next) => {
      people = next
    },
    access: (may) => {
      canWrite = may
      heard.push(may ? "can write" : "can read")
    },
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
    canWrite: () => canWrite,
    keeping,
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
    place,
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

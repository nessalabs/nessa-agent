import { memoryOutboxStore } from "@nessalabs/nessa-sync-web/testing"
import { DocErrorCode } from "@nessa/client"
import { describe, expect, it } from "vitest"
import {
  clock,
  connection,
  memoryKeys,
  newComputer,
  newRoom,
  settle,
  type Clock,
} from "../../testing/doc-window"
import { joinBytes } from "../../model/delivery"
import { LOOK_AGAIN_MS } from "./courier"
import { gatewayLiveDocs } from "./live-docs"

const RETRY_MS = 5_000

const lasting = (gatewayId: string) => gatewayId.replace(/\.\d+$/, "")

function newApp(
  room: ReturnType<typeof newRoom>,
  computer: ReturnType<typeof newComputer>,
  time: Clock,
  offered: string[],
) {
  const { boxes, keeping, kill } = computer.start(time.after)
  let removed = (_name: string) => {}
  const wire = connection({
    ...room.client("Ana"),
    personKey: async () => new Uint8Array(32).fill(7),
  })
  const asked: string[] = []
  const docs = gatewayLiveDocs({
    client: async (gatewayId) => {
      asked.push(gatewayId)
      if (!offered.includes(gatewayId)) throw new Error("offline")
      return wire.client
    },
    gateways: {
      lasting,
      current: (name) => offered.find((gatewayId) => lasting(gatewayId) === name),
      onRemoved: (listener) => (removed = listener),
    },
    after: time.after,
    retryMs: RETRY_MS,
    merge: async (updates) => joinBytes(updates),
    words: async () => "",
    outboxes: boxes,
    notSaved: async () => {},
    now: () => 50,
    ...(keeping ? { keeping } : {}),
  })
  const open = (gatewayId: string) =>
    docs
      .session(
        { gatewayId, artifactId: "trip" },
        { notSaved: async () => {}, notLive() {} },
      )
      .open({
        have: () => undefined,
        joined() {},
        changed() {},
        people() {},
        access() {},
        status() {},
        ended() {},
      })
  return {
    wire,
    kill,
    asked,
    open,
    offered,
    docs,
    remove: (name: string) => removed(name),
  }
}

const ready = async (check: () => boolean) => {
  for (let turn = 0; turn < 200 && !check(); turn += 1) {
    await new Promise((resolve) => setTimeout(resolve, 1))
    await settle()
  }
  expect(check()).toBe(true)
}

const rows = async (computer: ReturnType<typeof newComputer>) =>
  (await computer.store.left()).reduce((sum, { unsent }) => sum + unsent, 0)

async function typedAway(offered: string[]) {
  const room = newRoom(1)
  const computer = newComputer()
  const time = clock()
  const app = newApp(room, computer, time, offered)
  const doc = app.open(offered.at(-1) ?? "")
  await ready(() => room.calls.some((call) => call.startsWith("join")))
  await ready(() => room.desks.length === 1)
  for (let turn = 0; turn < 5; turn += 1) {
    await new Promise((resolve) => setTimeout(resolve, 1))
    await settle()
  }
  await app.wire.become("reconnecting")
  room.desks = []
  doc.change(Uint8Array.of(2))
  let kept = 0
  await ready(() => {
    void rows(computer).then((count) => (kept = count))
    return kept === 1
  })
  return { room, computer, time, app, doc }
}

describe("documents on gateways that come and go", () => {
  it("[DOCWIRE-009|test|gateway-called-otherwise] sends what was typed after a restart in which the gateway has another id", async () => {
    const { room, computer, app } = await typedAway(["guest:a.1", "guest:b.2"])
    app.kill()
    await app.wire.become("closed")
    const later = newApp(room, computer, clock(), ["guest:b.1"])
    await ready(() => room.log.length === 2)
    expect(room.log).toEqual([1, 2])
    expect(later.asked).toEqual(["guest:b.1"])
  })

  it("[DOCWIRE-009|test|gateway-called-otherwise] goes on in the same window when the gateway comes back under another id", async () => {
    const { room, time, app } = await typedAway(["guest:b.1"])
    app.offered.splice(0)
    await app.wire.become("closed")
    await time.pass(RETRY_MS)
    app.offered.push("guest:b.2")
    await app.wire.become("connected")
    await time.pass(RETRY_MS)
    await ready(() => room.log.length === 2)
    expect(app.asked.at(-1)).toBe("guest:b.2")
  })

  it("[DOCWIRE-009|test|gateway-removed] stops asking for a gateway that was removed once the document is closed, and keeps the typing", async () => {
    const { computer, time, app, doc } = await typedAway(["guest:b.1"])
    doc.leave()
    app.offered.splice(0)
    await app.wire.become("closed")
    await time.pass(RETRY_MS)
    await settle()
    const { length } = app.asked
    for (let turn = 0; turn < 5; turn += 1) await time.pass(LOOK_AGAIN_MS)
    expect(app.asked.length).toBe(length)
    expect(time.waiting()).toBe(1)
    expect(await rows(computer)).toBe(1)
  })
})

const about = {
  name: "Trip.md",
  mimeType: "text/markdown",
  size: 4,
  version: 1,
  digest: "d",
  recordedAt: 5,
  publisher: "agent" as const,
}

async function openedAt(gatewayId: string) {
  const room = newRoom(1)
  const computer = newComputer(memoryOutboxStore(), memoryKeys())
  const time = clock()
  const app = newApp(room, computer, time, [gatewayId])
  const doc = app.open(gatewayId)
  await ready(() => room.desks.length === 1)
  let copies = 0
  await ready(() => {
    void time.pass(500)
    void computer.store.copies().then((all) => (copies = all.length))
    return copies === 1
  })
  await app.docs.keepName({ gatewayId, artifactId: "trip" }, about)
  expect(await app.docs.kept()).toHaveLength(1)
  return { room, computer, time, app, doc }
}

describe("what is kept of documents", () => {
  it("[DOCAWAY-005|test|listed-while-away] lists them by name after a restart, under the gateway's id of now", async () => {
    const { computer, app, room } = await openedAt("guest:b.1")
    app.kill()
    const later = newApp(room, computer, clock(), ["guest:b.2"])
    expect(await later.docs.kept()).toEqual([
      {
        gatewayId: "guest:b.2",
        artifactId: "trip",
        about: { ...about, openedAt: 50 },
      },
    ])
    expect(await newApp(room, computer, clock(), []).docs.kept()).toEqual([])
  })

  it("[DOCAWAY-005|test|no-copy-no-row] lists no document whose text is not here", async () => {
    const { computer, app } = await openedAt("guest:b.1")
    const key = (await computer.docs.all())[0]?.key ?? ""
    await computer.store.drop({ scope: "guest:b", stream: "trip" }, key)
    expect(await app.docs.kept()).toEqual([])
  })

  it.each([
    [DocErrorCode.ArtifactNotFound, 0],
    [DocErrorCode.TemporarilyUnavailable, 1],
  ])(
    "[DOCAWAY-003|test|refused-while-closed] asks for closed documents too when the gateway is back (%s)",
    async (gone, left) => {
      const { room, computer, app, doc } = await openedAt("guest:b.1")
      doc.leave()
      app.kill()
      room.gone = gone
      newApp(room, computer, clock(), ["guest:b.1"])
      await ready(() => room.calls.at(-1)?.startsWith("keep") === true || left === 0)
      if (left === 0) await allGone(computer)
      await settle()
      expect(await computer.store.copies()).toHaveLength(left)
      expect(await computer.docs.all()).toHaveLength(left)
    },
  )

  it("[DOCAWAY-003|test|gateway-removed] deletes the key and the documents of a gateway that is removed", async () => {
    const { computer, app, doc } = await openedAt("guest:b.1")
    doc.leave()
    app.offered.splice(0)
    app.remove("guest:b")
    await allGone(computer)
    expect(await computer.docs.all()).toEqual([])
    expect(await computer.keys?.read("guest:b")).toBeUndefined()
  })
})

async function allGone(computer: ReturnType<typeof newComputer>) {
  let left = 1
  await ready(() => {
    void Promise.all([computer.store.copies(), computer.docs.all()]).then(
      ([copies, docs]) => (left = copies.length + docs.length),
    )
    return left === 0
  })
}

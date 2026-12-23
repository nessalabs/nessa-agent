import { memoryOutboxStore } from "@nessalabs/nessa-sync-web/testing"
import { DocErrorCode } from "@nessa/client/internal"
import { describe, expect, it, vi } from "vitest"
import type { PersonKeys } from "../../application/kept"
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
import { COPY_COMES_MS } from "./rechecks"

const RETRY_MS = 5_000

const lasting = (gatewayId: string) => gatewayId.replace(/\.\d+$/, "")

function newApp(
  room: ReturnType<typeof newRoom>,
  computer: ReturnType<typeof newComputer>,
  time: Clock,
  offered: string[],
  personKey = async (): Promise<Uint8Array> => new Uint8Array(32).fill(7),
  unsure = new Set<string>(),
) {
  const { boxes, keeping, kill } = computer.start(time.after)
  let changed = () => {}
  const wire = connection({
    ...room.client("Ana"),
    personKey,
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
      standing: (name) =>
        unsure.has(name) ? "unknown" : offered.includes(name) ? "here" : "gone",
      onStandings: (listener) => (changed = listener),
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
    changed: () => changed(),
    remove: (name: string) => {
      offered.splice(offered.indexOf(name), 1)
      changed()
    },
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

async function openedAt(gatewayId: string, keys: PersonKeys = memoryKeys()) {
  const room = newRoom(1)
  const computer = newComputer(memoryOutboxStore(), keys)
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
  it("[DOCAWAY-005|test|listed-while-away] lists them by name after a restart", async () => {
    const { computer, app, room } = await openedAt("home")
    app.kill()
    const later = newApp(room, computer, clock(), ["home"])
    expect(await later.docs.kept()).toEqual([
      {
        gatewayId: "home",
        artifactId: "trip",
        about: { ...about, openedAt: 50 },
      },
    ])
    expect(await newApp(room, computer, clock(), []).docs.kept()).toEqual([])
  })

  it("[DOCAWAY-005|test|no-copy-no-row] lists no document whose text is not here", async () => {
    const { computer, app } = await openedAt("home")
    const key = (await computer.docs.all())[0]?.key ?? ""
    await computer.store.drop({ scope: "home", stream: "trip" }, key)
    expect(await app.docs.kept()).toEqual([])
  })

  it.each([
    [DocErrorCode.ArtifactNotFound, 0],
    [DocErrorCode.TemporarilyUnavailable, 1],
  ])(
    "[DOCAWAY-003|test|refused-while-closed] asks for closed documents too when the gateway is back (%s)",
    async (gone, left) => {
      const { room, computer, app, doc } = await openedAt("home")
      doc.leave()
      app.kill()
      room.gone = gone
      newApp(room, computer, clock(), ["home"])
      await ready(() => room.calls.at(-1)?.startsWith("keep") === true || left === 0)
      if (left === 0) await allGone(computer)
      await settle()
      expect(await computer.store.copies()).toHaveLength(left)
      expect(await computer.docs.all()).toHaveLength(left)
    },
  )

  it("[DOCAWAY-003|test|gateway-removed] deletes the key and the documents of a gateway that is removed", async () => {
    const { computer, app, doc } = await openedAt("home")
    doc.leave()
    app.remove("home")
    await allGone(computer)
    expect(await computer.docs.all()).toEqual([])
    expect(await computer.keys?.read("home")).toBeUndefined()
  })

  it("[DOCAWAY-004|test|removed-with-a-stuck-keychain] deletes the key later, also after a restart, and keeps nothing meanwhile", async () => {
    const quiet = vi.spyOn(console, "error").mockImplementation(() => {})
    const keys = memoryKeys()
    const isStuck = { now: true }
    const forget = async (gateway: string) => {
      if (isStuck.now) throw new Error("The keychain is stuck")
      return keys.forget(gateway)
    }
    const { room, computer, app, doc } = await openedAt("home", { ...keys, forget })
    doc.leave()
    app.remove("home")
    await allGone(computer)
    expect(keys.held.has("home")).toBe(true)
    app.kill()
    const time = clock()
    const later = newApp(room, computer, time, ["home"])
    await later.docs.keepName({ gatewayId: "home", artifactId: "trip" }, about)
    expect(await computer.docs.all()).toEqual([])
    isStuck.now = false
    await settle()
    await time.pass(5_000)
    await ready(() => !keys.held.has("home"))
    await settle()
    expect(await computer.docs.gateways()).toEqual([])
    quiet.mockRestore()
  })

  it("[DOCAWAY-004|test|a-late-answer] keeps nothing when the gateway is removed while it answers", async () => {
    const { room, computer, app, doc } = await openedAt("home")
    doc.leave()
    app.kill()
    let answer = (_key: Uint8Array) => {}
    const asked = new Promise<Uint8Array>((resolve) => (answer = resolve))
    const later = newApp(room, computer, clock(), ["home"], () => asked)
    await settle()
    later.remove("home")
    await allGone(computer)
    answer(new Uint8Array(32).fill(7))
    await settle()
    expect(await computer.keys?.read("home")).toBeUndefined()
    expect(await computer.docs.all()).toEqual([])
  })

  it("[DOCAWAY-004|test|a-late-answer] brings no document back when it is closed after the removal", async () => {
    const { room, computer, app } = await openedAt("home")
    app.kill()
    const time = clock()
    const later = newApp(room, computer, time, ["home"])
    await later.wire.become("reconnecting")
    const doc = later.open("home")
    await settle()
    later.remove("home")
    await allGone(computer)
    doc.leave()
    await time.pass(500)
    await settle()
    expect(await computer.docs.all()).toEqual([])
    expect(await computer.store.copies()).toEqual([])
  })

  it("[DOCAWAY-004|test|a-late-answer] leaves the key of who is signed in now when an earlier answer comes late", async () => {
    const { room, computer, app, doc } = await openedAt("home")
    doc.leave()
    app.kill()
    const answers: ((key: Uint8Array) => void)[] = []
    const later = newApp(
      room,
      computer,
      clock(),
      ["home"],
      () => new Promise((resolve) => answers.push(resolve)),
    )
    await ready(() => answers.length === 1)
    await later.wire.become("reconnecting")
    await later.wire.become("connected")
    await ready(() => answers.length === 2)
    answers[1]?.(new Uint8Array(32).fill(9))
    await settle()
    answers[0]?.(new Uint8Array(32).fill(7))
    await settle()
    expect(await computer.keys?.read("home")).toEqual(new Uint8Array(32).fill(9))
  })

  it("[DOCAWAY-004|test|removed-while-closed] deletes what is kept of a gateway that was removed while the app was closed", async () => {
    const { room, computer, app, doc } = await openedAt("home")
    doc.leave()
    app.kill()
    const later = newApp(room, computer, clock(), [])
    await allGone(computer)
    expect(await computer.keys?.read("home")).toBeUndefined()
    expect(await later.docs.kept()).toEqual([])
  })

  it.each([
    ["while the app runs", true],
    ["while the app is closed", false],
  ])(
    "[DOCAWAY-004|test|only-a-key-left] deletes the key of a gateway removed %s when none of its documents is left",
    async (_, isOpen) => {
      const { room, computer, app, doc } = await openedAt("home")
      doc.leave()
      app.kill()
      room.gone = DocErrorCode.ArtifactNotFound
      const later = newApp(room, computer, clock(), ["home"])
      await allGone(computer)
      expect(await computer.keys?.read("home")).toBeDefined()
      if (isOpen) later.remove("home")
      else {
        later.kill()
        newApp(room, computer, clock(), [])
      }
      let key: Uint8Array | undefined = new Uint8Array()
      await ready(() => {
        void computer.keys?.read("home").then((read) => (key = read))
        return key === undefined
      })
      expect(await computer.docs.gateways()).toEqual([])
    },
  )

  it("[DOCAWAY-004|test|briefly-missing] deletes and shows nothing while it can't tell whether the gateway is set up", async () => {
    const { room, computer, app, doc } = await openedAt("home")
    doc.leave()
    app.kill()
    const unsure = new Set(["home"])
    const later = newApp(room, computer, clock(), [], undefined, unsure)
    await settle()
    expect(await later.docs.kept()).toEqual([])
    expect(await computer.docs.all()).toHaveLength(1)
    later.offered.push("home")
    unsure.clear()
    later.changed()
    expect(await later.docs.kept()).toHaveLength(1)
    later.remove("home")
    await allGone(computer)
  })

  it("[DOCAWAY-003|test|asked-again] asks again while a gateway can't tell", async () => {
    const { room, computer, app, doc } = await openedAt("home")
    doc.leave()
    app.kill()
    room.gone = DocErrorCode.TemporarilyUnavailable
    room.calls.length = 0
    const time = clock()
    newApp(room, computer, time, ["home"])
    await ready(() => room.calls.at(-1)?.startsWith("keep") === true)
    await settle()
    expect(await computer.docs.all()).toHaveLength(1)
    room.gone = DocErrorCode.ArtifactNotFound
    await time.pass(5_000)
    await allGone(computer)
  })

  it("[DOCAWAY-003|test|copy-made-room] forgets a document whose copy went to make room", async () => {
    const { room, computer, app, doc } = await openedAt("home")
    doc.leave()
    app.kill()
    const [record] = await computer.docs.all()
    await computer.store.drop({ scope: "home", stream: "trip" }, record?.key ?? "")
    const time = clock()
    newApp(room, computer, time, ["home"])
    await settle()
    expect(await computer.docs.all()).toHaveLength(1)
    await time.pass(COPY_COMES_MS)
    await allGone(computer)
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

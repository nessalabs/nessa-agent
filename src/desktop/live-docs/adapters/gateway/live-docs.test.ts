import { describe, expect, it } from "vitest"
import {
  clock,
  connection,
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
  const { boxes, kill } = computer.start(time.after)
  const wire = connection({
    ...room.client("Ana"),
    typingKey: async () => new Uint8Array(32).fill(7),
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
    },
    after: time.after,
    retryMs: RETRY_MS,
    merge: async (updates) => joinBytes(updates),
    words: async () => "",
    outboxes: boxes,
    notSaved: async () => {},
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
  return { wire, kill, asked, open, offered }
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

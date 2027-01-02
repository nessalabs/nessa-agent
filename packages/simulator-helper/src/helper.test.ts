import { spawn, spawnSync } from "node:child_process"
import {
  existsSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { request } from "node:http"
import { connect } from "node:net"
import { tmpdir } from "node:os"
import { join } from "node:path"
import process from "node:process"
import type { Readable } from "node:stream"
import { createInterface } from "node:readline"

import { afterEach, expect, it, vi } from "vitest"

import { NotDone } from "./asked"
import { Finger, quietMs } from "./finger"
import { Hands } from "./hands"
import { OwnHand, type Begin } from "./own-hand"
import { Simulator, spotsAfter } from "./simulator"
import { Packets, Poses, Stills } from "./picture"
import { appTurnOf, seenAt } from "./seen"
import { edgeOf, poseOf, uprightSpot } from "./turned"
import { buttonKind, keyKind, touchKind } from "./wire"

const device = "4F2E1B6A-0000-4000-8000-000000000001"
const library = "crates/nessa-simulators-apple/tests/stand-in/serve-sim"
const shipped = "crates/nessa-simulators-apple/src/helper.mjs"
const ended: (() => void)[] = []

const notAsked = () => Promise.reject(new Error("not asked"))
const unused = {
  folds: false,
  poses: { now: undefined, sideways: undefined, folding: notAsked },
  input: { fold: notAsked, tell: notAsked, ready: notAsked },
}

afterEach(() => {
  for (const end of ended.splice(0)) end()
})

function watched({ socket: path, request: asked }: { socket: string; request: string }) {
  const socket = connect(path)
  ended.push(() => socket.destroy())
  socket.write(asked)
  const packets: { kind: number; told: Buffer }[] = []
  let left = Buffer.alloc(0)
  let isBegun = false
  socket.on("data", (bytes: Buffer) => {
    left = Buffer.concat([left, bytes])
    const head = left.indexOf("\r\n\r\n")
    if (!isBegun && head >= 0) {
      isBegun = true
      left = left.subarray(head + 4)
    }
    while (isBegun && left.length >= 4 && left.length >= 4 + left.readUInt32BE()) {
      const end = 4 + left.readUInt32BE()
      packets.push({ kind: left[4]!, told: left.subarray(5, end) })
      left = left.subarray(end)
    }
  })
  const poses = () =>
    packets
      .filter(({ kind }) => kind === 5)
      .map(({ told }) => JSON.parse(told.toString()) as object)
  return { packets, poses }
}

async function helper(screen: object = {}) {
  const folder = mkdtempSync(join(tmpdir(), "phones-"))
  const showing = (next: object) =>
    writeFileSync(join(folder, "screen.json"), JSON.stringify(next))
  showing(screen)
  const child = spawn(process.execPath, [shipped, library, device], {
    env: { PATH: process.env.PATH, TMPDIR: folder, NESSA_STAND_IN_PHONES: folder },
    stdio: ["pipe", "ignore", "inherit", "pipe"],
  })
  ended.push(() => {
    child.kill("SIGKILL")
    rmSync(folder, { recursive: true, force: true })
  })
  const lines = createInterface({ input: child.stdio[3] as Readable })[
    Symbol.asyncIterator
  ]()
  const heard = async () =>
    JSON.parse(String((await lines.next()).value)) as Record<string, unknown>
  const ready = await heard()
  expect(ready).toEqual({
    ready: true,
    picture: { socket: expect.stringContaining(folder), request: expect.any(String) },
  })
  let id = 0
  return {
    child,
    folder,
    showing,
    watch: () => watched(ready.picture as { socket: string; request: string }),
    ask: async (asked: object) => {
      child.stdin?.write(`${JSON.stringify({ id: ++id, ...asked })}\n`)
      const { id: answered, ...told } = await heard()
      expect(answered).toBe(id)
      return told
    },
    done: () =>
      readFileSync(join(folder, `${device}.log`), "utf8")
        .trim()
        .split("\n")
        .map((line) => JSON.parse(line) as Record<string, unknown>)
        .slice(1),
  }
}

it("[SIM-009|test|the-shipped-helper-is-this-source] ships the helper this source builds", () => {
  const checked = spawnSync(
    process.execPath,
    ["packages/simulator-helper/build.mjs", "--check"],
    { encoding: "utf8" },
  )
  expect(checked.stderr).toBe("")
  expect(checked.status).toBe(0)
})

it("[SIM-005|test|elements] tells what is on the screen in fractions of it", async () => {
  const { ask } = await helper()
  expect(await ask({ ask: "describe" })).toEqual({
    ok: {
      elements: [
        {
          element: expect.stringMatching(/^[0-9a-f]{8}-e1$/) as string,
          role: "heading",
          label: "Settings",
          enabled: true,
          x: 0,
          y: 0.1,
          width: 1,
          height: 0.05,
        },
        {
          element: expect.stringMatching(/^[0-9a-f]{8}-e2$/) as string,
          role: "button",
          label: "General",
          enabled: true,
          x: 0.05,
          y: 0.25,
          width: 0.9,
          height: 0.05,
        },
      ],
    },
  })
})

it("[SIM-005|test|turned] says where things are the way the phone is seen, as measured on real phones", () => {
  const phone = { width: 1_206, height: 2_622 }
  const inner = { width: 2_007, height: 2_853, hingeDegrees: 180 }
  const upright = { width: 402, height: 874 }
  const wide = { width: 874, height: 402 }
  const large = { width: 669, height: 951 }
  const app = { isSystem: false, sideways: undefined }
  const system = { isSystem: true, sideways: undefined }
  const top = { x: 0, y: 0, w: 1, h: 0.25 }
  const first = ({ width, height }: { width: number; height: number }) => ({
    x: 0,
    y: 0,
    w: width,
    h: height / 4,
  })
  const held = { orientation: "landscape_left" }
  expect(seenAt(phone, { ...app, shown: upright }, first(upright))).toEqual(top)
  expect(seenAt({ ...phone, ...held }, { ...app, shown: wide }, first(wide))).toEqual(top)
  const strip = { x: 0.75, y: 0, w: 0.25, h: 1 }
  for (const reading of [
    { ...app, shown: upright },
    { ...system, shown: upright },
  ])
    expect(seenAt({ ...phone, ...held }, reading, first(upright))).toEqual(strip)
  expect(
    seenAt({ ...phone, ...held }, { ...system, shown: wide }, first(upright)),
  ).toEqual(strip)
  const open = [
    ["portrait", "landscape_left"],
    ["landscape_left", "portrait_upside_down"],
    ["landscape_right", "portrait"],
    ["portrait_upside_down", "landscape_right"],
  ] as const
  for (const [duoViewOrientation, orientation] of open) {
    const screen = { ...inner, duoViewOrientation, orientation }
    const drawn = orientation.startsWith("landscape")
      ? { width: 951, height: 669 }
      : large
    const reading = { ...app, shown: large }
    expect(seenAt(screen, reading, first(drawn)), orientation).toEqual(top)
  }
  const flat = { ...inner, orientation: "landscape_left" }
  const cover = { width: 466, height: 678 }
  expect(seenAt(flat, { ...system, shown: cover }, first(large))).toEqual(strip)
  const small = { width: 469, height: 669 }
  expect(seenAt(flat, { ...app, shown: small }, { x: 0, y: 0, w: 469, h: 669 })).toEqual({
    x: 0.2534,
    y: 0,
    w: 0.4932,
    h: 1,
  })
  const beside = { x: 900, y: -50, w: 40, h: 40 }
  expect(seenAt(phone, { ...app, shown: upright }, beside)).toMatchObject({ w: 0, h: 0 })
})

it("[SIM-006|test|turned] touches an item by name where it is seen on a phone that is open", async () => {
  const { ask, done } = await helper({ folds: true })
  await ask({ ask: "fold", degrees: 180 })
  const items = async () =>
    ((await ask({ ask: "describe" })) as { ok: { elements: { element: string }[] } }).ok
      .elements
  await vi.waitFor(async () => {
    const item = (await items())[1]
    expect(item).toMatchObject({ x: 0.05, y: 0.25, width: 0.9 })
    expect(await ask({ ask: "tapElement", element: item?.element })).toEqual({
      ok: { at: { x: 0.5, y: 0.275 } },
    })
    expect(done().at(-1)).toEqual({ input: 3, type: "end", x: 0.275, y: 0.5 })
  })
})

it("[SIM-006|test|turned] remembers which way an app was drawn when the phone goes on to upside down", async () => {
  const { ask, done, showing } = await helper()
  showing({ screen: { width: 800, height: 400 } })
  await ask({ ask: "turn", to: "landscape_right" })
  await ask({ ask: "turn", to: "portrait_upside_down" })
  const { ok } = (await ask({ ask: "describe" })) as {
    ok: { elements: { element: string }[] }
  }
  await ask({ ask: "tapElement", element: ok.elements[1]?.element })
  expect(done().at(-1)).toEqual({
    input: 3,
    type: "end",
    x: expect.closeTo(0.45, 5),
    y: 0.25,
  })
})

it("[SIM-006|test|gone-refused] taps an element that is there and refuses one that is gone", async () => {
  const { ask, done, showing } = await helper()
  const { ok } = (await ask({ ask: "describe" })) as {
    ok: { elements: { element: string }[] }
  }
  const { element } = ok.elements[1]!
  const tap = { ask: "tapElement", element }
  const other = await helper()
  await other.ask({ ask: "describe" })
  expect(await other.ask(tap)).toMatchObject({ why: "gone" })
  expect(other.done()).toEqual([])
  expect(await ask(tap)).toEqual({ ok: { at: { x: 0.5, y: 0.275 } } })
  showing({ nodes: [] })
  expect(await ask(tap)).toMatchObject({ why: "gone" })
  expect(done()).toEqual([
    { input: 3, type: "begin", x: 0.5, y: 0.275 },
    { input: 3, type: "end", x: 0.5, y: 0.275 },
  ])
})

it("[SIM-006|test|says-where] says the middle of what is seen of an item that is partly off the screen", async () => {
  const { ask, showing } = await helper()
  const frame = { x: 20, y: 760, w: 360, h: 80 }
  showing({ nodes: [{ ref: "@e1", role: "button", enabled: true, frame }] })
  const { ok } = (await ask({ ask: "describe" })) as {
    ok: { elements: { element: string }[] }
  }
  const tap = { ask: "tapElement", element: ok.elements[0]!.element }
  expect(await ask(tap)).toEqual({ ok: { at: { x: 0.5, y: 0.975 } } })
})

it("[SIM-006|test|unread-refused] touches nothing by name while the screen can't be read", async () => {
  const { ask, done, showing } = await helper()
  const { ok } = (await ask({ ask: "describe" })) as {
    ok: { elements: { element: string }[] }
  }
  showing({ blind: true })
  const tap = { ask: "tapElement", element: ok.elements[1]!.element }
  expect(await ask(tap)).toMatchObject({ why: "refused" })
  expect(done()).toEqual([])
})

it("[SIM-007|test|turned-phone] touches the same spot whichever way the phone is turned", async () => {
  const { ask, done, showing } = await helper()
  const tap = { ask: "tapSpot", at: { x: 0.25, y: 0.5 } }
  await ask(tap)
  const turned = { width: 800, height: 400 }
  showing({ orientation: "landscape_left", screen: turned })
  await ask(tap)
  expect(done()).toEqual([
    { input: 3, type: "begin", x: 0.25, y: 0.5 },
    { input: 3, type: "end", x: 0.25, y: 0.5 },
    { input: 3, type: "begin", x: 0.5, y: 0.75 },
    { input: 3, type: "end", x: 0.5, y: 0.75 },
  ])
  const upright = { width: 1206, height: 2622 }
  const sideways = { width: 2622, height: 1206 }
  const spot = { x: 0.25, y: 0.5 }
  expect(uprightSpot({ ...upright, orientation: "landscape_right" }, spot)).toEqual({
    x: 0.5,
    y: 0.25,
  })
  expect(uprightSpot({ ...sideways, orientation: "landscape_right" }, spot)).toEqual(spot)
  for (const size of [upright, sideways])
    expect(uprightSpot({ ...size, orientation: "portrait_upside_down" }, spot)).toEqual({
      x: 0.75,
      y: 0.5,
    })
})

it("[SIM-020|test|folds] folds a phone to any angle, and refuses one that can't be folded", async () => {
  const { ask, done, showing } = await helper()
  expect(await ask({ ask: "fold", degrees: 90 })).toMatchObject({ why: "refused" })
  showing({ folds: true })
  const angles = [0, 51.5, 180]
  for (const degrees of angles)
    expect(await ask({ ask: "fold", degrees })).toEqual({ ok: {} })
  expect(done()).toEqual(angles.map((folded) => ({ folded })))
})

it("[SIM-020|test|turns] turns the phone and answers once it is turned", async () => {
  const { ask, done, showing, watch } = await helper()
  expect(await ask({ ask: "turn", to: "landscape_left" })).toEqual({ ok: {} })
  await ask({ ask: "tapSpot", at: { x: 0.25, y: 0.5 } })
  expect(done()).toEqual([
    { turned: "landscape_left" },
    { input: 3, type: "begin", x: 0.5, y: 0.75 },
    { input: 3, type: "end", x: 0.5, y: 0.75 },
  ])
  const { poses } = watch()
  await vi.waitFor(() =>
    expect(poses()).toEqual([{ turn: 90, orientation: "landscape_left" }]),
  )
  showing({ stuck: true })
  expect(await ask({ ask: "turn", to: "portrait" })).toMatchObject({ why: "refused" })
}, 10_000)

it("[SIM-020|test|picture-says-how] says between the pieces of the picture how the phone is held and folded", async () => {
  const { ask, watch } = await helper({ folds: true })
  const { packets, poses } = watch()
  const closed = { turn: 0, orientation: "portrait", hinge: 0 }
  await vi.waitFor(() => expect(poses()).toEqual([closed]))
  await ask({ ask: "fold", degrees: 130 })
  await vi.waitFor(() => expect(poses().at(-1)).toMatchObject({ hinge: 130 }))
  const hinges = poses().map((pose) => (pose as { hinge: number }).hinge)
  expect(hinges.length).toBeGreaterThan(2)
  expect(hinges).toEqual([...hinges].sort((a, b) => a - b))
  await ask({ ask: "turn", to: "landscape_right" })
  await vi.waitFor(() =>
    expect([closed, ...poses().slice(-2)]).toEqual([
      closed,
      { turn: 90, orientation: "portrait", hinge: 130 },
      { turn: 0, orientation: "landscape_right", hinge: 130 },
    ]),
  )
  const stills = () => packets.filter(({ kind }) => kind !== 5)
  await vi.waitFor(() => expect(stills()).toHaveLength(2))
  expect(stills().map(({ kind }) => kind)).toEqual([4, 4])
})

it("[SIM-020|test|picture-says-how] says the asked angle only once the phone says nothing else for a second", async () => {
  const waits: (() => void)[] = []
  const poses = new Poses(() => new Promise<void>((done) => waits.push(done)))
  const at = (hinge: number) => ({ turn: 0, orientation: "portrait", hinge }) as const
  poses.hear(at(0))
  await poses.folding(async () => poses.hear(at(180)))
  expect(poses.now).toEqual(at(0))
  poses.hear(at(20))
  waits.pop()?.()
  await Promise.resolve()
  expect(poses.now).toEqual(at(20))
  await poses.folding(async () => poses.hear(at(90)))
  waits.pop()?.()
  await Promise.resolve()
  expect(poses.now).toEqual(at(90))
})

it("[SIM-020|test|unfolded] goes from video to whole pictures once a phone turns out to fold, since the inner screen has no video", async () => {
  const { ask, watch, showing } = await helper()
  const { packets, poses } = watch()
  await vi.waitFor(() => expect(packets.length).toBeGreaterThan(5))
  expect(packets.slice(0, 5).map(({ kind }) => kind)).toEqual([5, 4, 1, 2, 3])
  expect(packets[3]!.told).toHaveLength(3_000_000)
  showing({ folds: true })
  await ask({ ask: "fold", degrees: 180 })
  await vi.waitFor(() => {
    const pictures = packets.filter(({ kind }) => kind === 4)
    expect(pictures.at(-1)?.told.toString("latin1", 0, 5)).toBe("inner")
  })
  await vi.waitFor(() => expect(poses().at(-1)).toMatchObject({ hinge: 180 }))
})

it("[SIM-020|test|unfolded] finds each picture in the stream however it is cut", () => {
  const shots = [Buffer.from("one\r\n\r\n"), Buffer.from("two"), Buffer.alloc(900, 3)]
  const stream = Buffer.concat(
    shots.flatMap((shot) => [
      Buffer.from(`--frame\r\nContent-Length: ${shot.length}\r\n\r\n`),
      shot,
      Buffer.from("\r\n"),
    ]),
  )
  for (const cut of [1, 3, 40, 5_000]) {
    const stills = new Stills()
    const found: Buffer[] = []
    for (let at = 0; at < stream.length; at += cut)
      found.push(...stills.next(stream.subarray(at, at + cut)))
    expect(found, `${cut}`).toEqual(shots)
  }
  expect(() => new Stills().next(Buffer.from("--frame\r\n\r\n"))).toThrow()
})

it("[SIM-020|test|picture-says-how] finds where a piece of the picture ends however it is cut", () => {
  const piece = (length: number) => {
    const bytes = Buffer.alloc(4 + length)
    bytes.writeUInt32BE(length)
    return bytes
  }
  const whole = Buffer.concat([piece(3), piece(0), piece(9)])
  for (const cut of [1, 2, 3, 5, 7, 30]) {
    const packets = new Packets()
    const between: number[] = []
    for (let at = 0; at < whole.length;) {
      at += packets.next(whole.subarray(at, Math.min(at + cut, whole.length)))
      if (packets.isBetween) between.push(at)
    }
    expect(between, `${cut}`).toEqual([7, 11, 24])
  }
})

it("[SIM-020|test|unfolded] shows and touches the inner screen the way the phone is held", () => {
  const open = { width: 2_007, height: 2_853, hingeDegrees: 180 }
  expect(uprightSpot(open, { x: 0.25, y: 0.1 })).toEqual({ x: 0.1, y: 0.75 })
  expect(poseOf({ ...open, duoViewOrientation: "landscape_left" })).toEqual({
    turn: 180,
    orientation: "landscape_left",
    hinge: 180,
  })
  expect(poseOf({ width: 0, height: 0 })).toBeUndefined()
})

it("[SIM-007|test|turned-elsewhere] taps no item by name when how the phone is turned is not known, and still touches a place", async () => {
  const { ask, done, showing } = await helper()
  const { ok } = (await ask({ ask: "describe" })) as {
    ok: { elements: { element: string }[] }
  }
  showing({ screen: { width: 800, height: 400 } })
  const tap = { ask: "tapElement", element: ok.elements[1]!.element }
  expect(await ask(tap)).toMatchObject({ why: "refused" })
  expect(done()).toEqual([])
  expect(await ask({ ask: "tapSpot", at: { x: 0.25, y: 0.5 } })).toMatchObject({ ok: {} })
  const upright = { width: 1206, height: 2622 }
  const wide = { width: 800, height: 400 }
  const reading = { shown: wide, isSystem: false, sideways: undefined }
  const down = { ...upright, orientation: "portrait_upside_down" }
  expect(appTurnOf(upright, reading)).toBeUndefined()
  expect(appTurnOf(down, reading)).toBeUndefined()
  expect(appTurnOf(down, { ...reading, sideways: 270 })).toBe(270)
  expect(appTurnOf(upright, { ...reading, isSystem: true })).toBe(0)
})

it("[SIM-007|test|does-not-read-first] touches a place without asking what is on the screen, so a slow answer never holds it up", async () => {
  const { ask, done } = await helper({ hangs: true })
  await ask({ ask: "tapSpot", at: { x: 0.25, y: 0.5 } })
  expect(done().map(({ type }) => type)).toEqual(["begin", "end"])
})

it("[SIM-007|test|no-accessibility] still touches the phone when what is on its screen can't be read", async () => {
  const { ask, done } = await helper({ blind: true })
  expect(await ask({ ask: "tapSpot", at: { x: 0.25, y: 0.5 } })).toEqual({
    ok: { at: { x: 0.25, y: 0.5 } },
  })
  expect(await ask({ ask: "describe" })).toMatchObject({
    why: "refused",
    words: "Accessibility unavailable on this simulator.",
  })
  expect(done().map(({ type }) => type)).toEqual(["begin", "end"])
})

it("[SIM-006|test|settled] waits until a phone that was just opened says its real screen, and not for ever", async () => {
  const closed = { width: 1_398, height: 2_034 }
  const half = { ...closed, hingeDegrees: 130 }
  const open = { width: 2_007, height: 2_853, hingeDegrees: 130 }
  const told = async (folds: boolean, says: readonly object[]) => {
    let time = 0
    const asked: object[] = []
    const simulator = new Simulator({
      ...unused,
      folds,
      get: async () => {
        const body = says[Math.min(asked.length, says.length - 1)]!
        asked.push(body)
        return { status: 200, body }
      },
      pasteboard: notAsked,
      input: { ...unused.input, send: async () => {} },
      wait: async (ms) => void (time += ms),
      now: () => time,
      run: "r",
    })
    const tap = { id: 1, ask: "tapSpot", at: { x: 0.5, y: 0.5 } } as const
    await simulator.answer(tap)
    const first = asked.length
    await simulator.answer(tap)
    expect(asked.length).toBe(first + 1)
    return { first, last: asked.at(-1), time }
  }
  const unknown = { width: 0, height: 0 }
  expect(await told(true, [unknown, closed, half, open])).toMatchObject({
    first: 5,
    last: open,
  })
  expect(await told(false, [unknown, closed])).toMatchObject({ first: 2, last: closed })
  expect((await told(true, [closed])).time).toBeLessThan(2_200)
})

it("[SIM-020|test|first-fold] gets the hinge going when the phone opens, and asks a refused fold again", async () => {
  const folds: { degrees: number; refuse: () => void; take: () => void }[] = []
  let hingeDegrees = 30
  const phone = () =>
    new Simulator({
      ...unused,
      folds: true,
      poses: { ...unused.poses, folding: (fold) => fold() },
      get: async () => ({
        status: 200,
        body: { width: 1_398, height: 2_034, hingeDegrees },
      }),
      pasteboard: notAsked,
      input: {
        ...unused.input,
        send: notAsked,
        ready: async () => {},
        fold: (degrees) =>
          new Promise((take, failed) =>
            folds.push({
              degrees,
              take,
              refuse: () => failed(new NotDone("refused", "too slow")),
            }),
          ),
      },
      wait: async () => {},
      now: () => 0,
      run: "r",
    })
  const asked = () => folds.map(({ degrees }) => degrees)
  const ready = { id: 1, ask: "ready", isTouchOff: false } as const
  const fold = (degrees: number) => ({ id: 2, ask: "fold", degrees }) as const

  const simulator = phone()
  expect(await simulator.answer(ready)).toBeUndefined()
  await vi.waitFor(() => expect(asked()).toEqual([30]))
  hingeDegrees = 120
  folds[0]!.refuse()
  await vi.waitFor(() => expect(asked()).toEqual([30, 120]))
  const opened = simulator.answer(fold(90))
  await vi.waitFor(() => expect(asked()).toEqual([30, 120, 90]))
  folds[1]!.refuse()
  folds[2]!.refuse()
  await vi.waitFor(() => expect(asked()).toEqual([30, 120, 90, 90]))
  folds[3]!.take()
  expect(await opened).toBeUndefined()
  await simulator.answer(ready)
  expect(asked()).toHaveLength(4)

  const refused = simulator.answer(fold(10)).catch((error: unknown) => error)
  for (const at of [4, 5, 6]) {
    await vi.waitFor(() => expect(asked()).toHaveLength(at + 1))
    folds[at]!.refuse()
  }
  expect(await refused).toMatchObject({ why: "refused" })
  expect(asked().slice(4)).toEqual([10, 10, 10])
  folds.length = 0

  const cold = phone()
  for (const opening of [1, 2]) {
    await cold.answer(ready)
    for (const at of [1, 2, 3]) {
      await vi.waitFor(() => expect(asked()).toHaveLength(3 * (opening - 1) + at))
      folds.at(-1)!.refuse()
    }
    await new Promise((done) => setTimeout(done))
  }
  expect(asked()).toHaveLength(6)
})

it("[SIM-007|test|slow-phone] a drag on a slow phone skips steps, on a quick one it skips none, and both end where they should", async () => {
  let time = 0
  let took = 200
  const sent: { type?: string; y?: number }[] = []
  const slow = new Simulator({
    get: (path) =>
      Promise.resolve({
        status: 200,
        body:
          path === "/config"
            ? { width: 1206, height: 2622 }
            : { screen: { width: 400, height: 800 }, nodes: [] },
      }),
    pasteboard: () => Promise.reject(new Error("not asked")),
    ...unused,
    input: {
      ...unused.input,
      send: (_, message) => {
        time += took
        sent.push(message)
        return Promise.resolve()
      },
    },
    wait: (ms) => {
      time += ms
      return Promise.resolve()
    },
    now: () => time,
    run: "r",
  })
  const to = { x: 0.5, y: 0.2 }
  await slow.answer({
    id: 1,
    ask: "drag",
    from: { x: 0.5, y: 0.8 },
    to,
    milliseconds: 5000,
  })
  expect(time).toBeLessThan(6_000)
  expect(sent.at(-1)).toMatchObject({ type: "end", y: expect.closeTo(0.2, 5) as number })
  sent.length = 0
  took = 0
  await slow.answer({
    id: 2,
    ask: "drag",
    from: { x: 0.5, y: 0.8 },
    to,
    milliseconds: 48,
  })
  expect(sent.map(({ type, y }) => [type, Math.round((y ?? 0) * 10)])).toEqual([
    ["begin", 8],
    ["move", 6],
    ["move", 4],
    ["move", 2],
    ["end", 2],
  ])
})

it("[SIM-007|test|finger-lifted] lifts the finger where it was when a move fails", async () => {
  const { ask, done } = await helper({ refuses: "move" })
  const drag = { ask: "drag", from: { x: 0.5, y: 0.8 }, to: { x: 0.5, y: 0.2 } }
  expect(await ask({ ...drag, milliseconds: 100 })).toMatchObject({ why: "perhapsDone" })
  expect(done().map(({ type, y }) => [type, y])).toEqual([
    ["begin", 0.8],
    ["end", 0.8],
  ])
})

it("[SIM-007|test|finger-lifted] says touch went off halfway through a swipe, not only that it failed", async () => {
  const swiping = (failsAt: string) => {
    const sent: string[] = []
    const simulator = new Simulator({
      get: () => Promise.resolve({ status: 200, body: { width: 1206, height: 2622 } }),
      pasteboard: () => Promise.reject(new Error("unused")),
      ...unused,
      input: {
        ...unused.input,
        send: (_, message) => {
          const { type } = message as { type: string }
          sent.push(type)
          return type === failsAt
            ? Promise.reject(new NotDone("touchOff", "off"))
            : Promise.resolve()
        },
      },
      wait: () => Promise.resolve(),
      now: () => 0,
      run: "r",
    })
    const drag = { from: { x: 0.5, y: 0.8 }, to: { x: 0.5, y: 0.2 }, milliseconds: 48 }
    const answer = simulator.answer({ id: 1, ask: "drag", ...drag })
    return answer.then(
      () => undefined,
      (error: unknown) => ({ error, sent }),
    )
  }
  expect(await swiping("begin")).toMatchObject({
    error: { why: "touchOff", isBegun: false },
    sent: ["begin"],
  })
  expect(await swiping("move")).toMatchObject({
    error: { why: "touchOff", isBegun: true },
    sent: ["begin", "move", "end"],
  })
})

it("[SIM-007|test|drag] moves in even steps from the first place to the last", async () => {
  const { ask, done } = await helper()
  const drag = { from: { x: 0.5, y: 0.8 }, to: { x: 0.5, y: 0.2 }, milliseconds: 48 }
  expect(spotsAfter(drag).map(({ y }) => Math.round(y * 10))).toEqual([6, 4, 2])
  expect(await ask({ ask: "drag", ...drag })).toEqual({ ok: {} })
  const [first, ...rest] = done().map(({ type }) => type)
  expect([first, rest.at(-1), new Set(rest.slice(0, -1))]).toEqual([
    "begin",
    "end",
    new Set(["move"]),
  ])
  expect(done().at(-1)).toMatchObject({ y: expect.closeTo(0.2, 5) as number })
})

const touching = (touch: string) => {
  let step = 0
  return (y: number, lifted = false) => ({
    ask: "touch",
    touch,
    step: step++,
    at: { x: 0.5, y },
    lifted,
  })
}

it("[SIM-018|test|follows,lifted,once] follows a finger step by step, and does a step it knows only once", async () => {
  const { ask, done } = await helper()
  const at = touching("a")
  const down = at(0.8)
  expect(await ask(down)).toEqual({ ok: {} })
  expect(done().map(({ type }) => type)).toEqual(["begin"])
  await ask(down)
  await ask(at(0.8))
  const moved = at(0.5)
  await ask(moved)
  await ask(moved)
  const up = at(0.2, true)
  await ask(up)
  await ask(up)
  await ask(down)
  expect(done().map(({ type, y }) => [type, y])).toEqual([
    ["begin", 0.8],
    ["move", 0.5],
    ["move", 0.2],
    ["end", 0.2],
  ])
})

it("[SIM-018|test|one-finger] lifts a finger before another goes down or anything else is done", async () => {
  const { ask, done } = await helper()
  const [first, second] = [touching("a"), touching("b")]
  await ask(first(0.8))
  await ask(second(0.4))
  await ask(first(0.7))
  await ask(touching("a")(0.8))
  await ask({ ask: "press", button: "home" })
  await ask(second(0.3, true))
  expect(done().map(({ type, y, button }) => button ?? [type, y])).toEqual([
    ["begin", 0.8],
    ["end", 0.8],
    ["begin", 0.4],
    ["end", 0.4],
    "home",
  ])
})

it("[SIM-018|test|from-the-edge] tells a finger that moves up from the bottom edge as one, and a tap there as a tap", async () => {
  const { ask, done } = await helper()
  const swipe = touching("a")
  await ask(swipe(0.98))
  expect(done()).toEqual([])
  await ask(swipe(0.6))
  await ask(swipe(0.4, true))
  const tap = touching("b")
  await ask(tap(0.98))
  await ask(tap(0.98, true))
  expect(done().map(({ type, edge }) => [type, edge])).toEqual([
    ["begin", 3],
    ["move", 3],
    ["move", 3],
    ["end", 3],
    ["begin", undefined],
    ["end", undefined],
  ])
})

it("[SIM-018|test|once] knows a finger that came before many others, and says when touch is switched off under one", async () => {
  const sent: string[] = []
  let isOff = false
  const finger = new Finger({
    screen: () => Promise.resolve({ width: 1206, height: 2622 }),
    send: (touch) => {
      if (isOff) return Promise.reject(new NotDone("touchOff", "off"))
      sent.push((touch as { type: string }).type)
      return Promise.resolve()
    },
    wait: () => new Promise<void>(() => {}),
    now: () => 0,
  })
  const step = (touch: string, number: number, y = 0.5) =>
    finger.step({ touch, step: number, at: { x: 0.5, y }, lifted: false })
  for (const touch of ["a", "b", "c"]) await step(touch, 0)
  const before = sent.length
  await step("a", 0)
  await step("b", 0)
  expect(sent).toHaveLength(before)
  await step("d", 0)
  isOff = true
  await expect(step("d", 1, 0.2)).rejects.toMatchObject({
    why: "touchOff",
    isBegun: true,
  })
})

function byHand(
  fails: (type: string, sent: readonly string[]) => Error | undefined,
  answered: (sent: string) => Promise<void> = () => Promise.resolve(),
) {
  let time = 0
  const waits: { until: number; go: () => void }[] = []
  const sent: string[] = []
  const finger = new Finger({
    screen: () => Promise.resolve({ width: 1206, height: 2622 }),
    send: (touch) => {
      const { type, edge } = touch as { type: string; edge?: number }
      const error = fails(type, sent)
      const said = edge ? `${type} ${edge}` : type
      sent.push(said)
      return error ? Promise.reject(error) : answered(said)
    },
    wait: (ms) => new Promise((go) => waits.push({ until: time + ms, go })),
    now: () => time,
  })
  const passed = async (ms: number) => {
    time += ms
    for (const wait of waits.filter(({ until }) => until <= time)) wait.go()
    await new Promise((done) => setTimeout(done))
  }
  const step = (number: number, y: number) =>
    finger.step({ touch: "a", step: number, at: { x: 0.5, y }, lifted: false })
  return { finger, sent, passed, step }
}

it("[SIM-018|test|from-the-edge] holds a finger that rests at the bottom edge, and a move after it is still from the edge", async () => {
  const { finger, sent, passed, step } = byHand(() => undefined)
  await step(0, 0.98)
  expect(sent).toEqual([])
  await passed(300)
  expect(sent).toEqual(["begin 3"])
  await step(1, 0.5)
  await finger.lift()
  expect(sent).toEqual(["begin 3", "move 3", "end 3"])
})

it("[SIM-018|test|one-finger] puts no finger down until the one before is lifted, however late that is told", async () => {
  let told = () => {}
  const begun = new Promise<void>((done) => (told = done))
  const { finger, sent, passed, step } = byHand(
    () => undefined,
    (type) => (type === "begin 3" ? begun : Promise.resolve()),
  )
  await step(0, 0.98)
  await passed(300)
  await passed(quietMs)
  const next = finger.step({
    touch: "b",
    step: 0,
    at: { x: 0.5, y: 0.5 },
    lifted: false,
  })
  await passed(0)
  expect(sent).toEqual(["begin 3"])
  told()
  await next
  expect(sent).toEqual(["begin 3", "end 3", "begin"])
})

it("[SIM-018|test|one-finger] lifts the first of two fingers that come at once", async () => {
  const { finger, sent } = byHand(() => undefined)
  const down = (touch: string) =>
    finger.step({ touch, step: 0, at: { x: 0.5, y: 0.5 }, lifted: false })
  await Promise.all([down("a"), down("b")])
  expect(sent).toEqual(["begin", "end", "begin"])
})

it("[SIM-018|test|lifted] lifts a finger that is perhaps down, and tries once more when lifting fails", async () => {
  const perhaps = byHand((type) =>
    type === "begin" ? new NotDone("perhapsDone", "cut off") : undefined,
  )
  await expect(perhaps.step(0, 0.5)).rejects.toMatchObject({ why: "perhapsDone" })
  expect(perhaps.sent).toEqual(["begin", "end"])

  const refused = byHand(() => new NotDone("refused", "no"))
  await expect(refused.step(0, 0.5)).rejects.toMatchObject({ why: "refused" })
  expect(refused.sent).toEqual(["begin"])

  const stuck = byHand((type) =>
    type === "end" ? new NotDone("notDone", "no") : undefined,
  )
  await stuck.step(0, 0.5)
  await expect(stuck.finger.lift()).rejects.toMatchObject({ why: "notDone" })
  await expect(stuck.finger.lift()).rejects.toMatchObject({ why: "notDone" })
  await stuck.finger.lift()
  expect(stuck.sent).toEqual(["begin", "end", "end"])
})

it("[SIM-018|test|one-finger] refuses the next finger when the one before can't be lifted, and takes the one after it", async () => {
  const sent: string[] = []
  const finger = new Finger({
    screen: async () => ({ width: 400, height: 800 }),
    send: async (touch) => {
      const { type } = touch as { type: string }
      sent.push(type)
      if (type === "end" && sent.length < 5) throw new NotDone("notDone", "no answer")
    },
    wait: () => new Promise(() => {}),
    now: () => 0,
  })
  const at = { x: 0.5, y: 0.5 }
  await finger.step({ touch: "a", step: 0, at, lifted: false })
  const next = finger.step({ touch: "b", step: 0, at, lifted: false })
  await expect(next).rejects.toMatchObject({ why: "notDone" })
  expect(sent).toEqual(["begin", "end", "end"])
  await finger.step({ touch: "c", step: 0, at, lifted: false })
  expect(sent).toEqual(["begin", "end", "end", "begin"])
})

it("[SIM-018|test|left-down] lifts a finger nobody tells about any more, and one whose step fails", async () => {
  let time = 0
  const waits: { until: number; go: () => void }[] = []
  const passed = async (ms: number) => {
    time += ms
    for (const wait of waits.filter(({ until }) => until <= time)) wait.go()
    await new Promise((done) => setTimeout(done))
  }
  const sent: string[] = []
  const refused: string[] = []
  const finger = new Finger({
    screen: () => Promise.resolve({ width: 1206, height: 2622 }),
    send: (touch) => {
      const { type } = touch as { type: string }
      if (refused.includes(type)) return Promise.reject(new NotDone("refused", "no"))
      sent.push(type)
      return Promise.resolve()
    },
    wait: (ms) => new Promise((go) => waits.push({ until: time + ms, go })),
    now: () => time,
  })
  const step = (touch: string, number: number, y: number) =>
    finger.step({ touch, step: number, at: { x: 0.5, y }, lifted: false })
  await step("a", 0, 0.5)
  await passed(quietMs - 1)
  await step("a", 1, 0.5)
  await passed(1)
  expect(sent).toEqual(["begin"])
  await passed(quietMs)
  expect(sent).toEqual(["begin", "end"])
  await step("b", 0, 0.5)
  refused.push("move")
  await expect(step("b", 1, 0.4)).rejects.toMatchObject({ why: "perhapsDone" })
  expect(sent).toEqual(["begin", "end", "begin", "end"])
})

it("[SIM-007|test|from-the-edge] a drag from the bottom edge is told as one, whichever way the phone is turned", async () => {
  const { ask, done } = await helper()
  const to = { x: 0.5, y: 0.2 }
  const drag = (y: number) =>
    ask({ ask: "drag", from: { x: 0.5, y }, to, milliseconds: 32 })
  await drag(0.98)
  expect(new Set(done().map(({ edge }) => edge))).toEqual(new Set([3]))
  const before = done().length
  await drag(0.9)
  await ask({ ask: "tapSpot", at: { x: 0.5, y: 0.98 } })
  expect(
    new Set(
      done()
        .slice(before)
        .map(({ edge }) => edge),
    ),
  ).toEqual(new Set([undefined]))
  const upright = { width: 1206, height: 2622 }
  const low = { x: 0.5, y: 0.98 }
  expect(edgeOf({ ...upright, orientation: "landscape_left" }, low)).toBe(4)
  expect(edgeOf({ ...upright, orientation: "landscape_right" }, low)).toBe(1)
  expect(edgeOf({ ...upright, orientation: "portrait_upside_down" }, low)).toBe(2)
})

it("[SIM-007|test|any-letter] pastes the text as it is", async () => {
  const { ask, done } = await helper()
  const text = 'नमस्ते 👋\n"quoted"'
  expect(await ask({ ask: "type", text })).toEqual({ ok: {} })
  expect(done()).toEqual([
    { pasteboard: text },
    { input: 6, type: "down", usage: 0xe3 },
    { input: 6, type: "down", usage: 0x19 },
    { input: 6, type: "up", usage: 0x19 },
    { input: 6, type: "up", usage: 0xe3 },
  ])
})

it("[SIM-007|test|by-keys] presses the keys of a US keyboard, and pastes only what it has no key for", async () => {
  const { ask, done } = await helper()
  expect(await ask({ ask: "type", text: "aZ? é", byKeys: true })).toEqual({ ok: {} })
  const pressed = done().map(({ pasteboard, type, usage }) => pasteboard ?? [type, usage])
  const key = (usage: number) => [
    ["down", usage],
    ["up", usage],
  ]
  const shifted = (usage: number) => [["down", 0xe1], ...key(usage), ["up", 0xe1]]
  expect(pressed).toEqual([
    ...key(0x04),
    ...shifted(0x1d),
    ...shifted(0x38),
    ...key(0x2c),
    "é",
    ["down", 0xe3],
    ...key(0x19),
    ["up", 0xe3],
  ])
})

it("[SIM-007|test|buttons] presses the home and the side button", async () => {
  const { ask, done } = await helper()
  await ask({ ask: "press", button: "home" })
  await ask({ ask: "press", button: "side" })
  expect(done()).toEqual([
    { input: 4, button: "home" },
    { input: 4, button: "lock" },
  ])
})

it("[SIM-007|test|by-keys-broken] says a text may be half typed when a later letter fails, and that nothing was done when the first does", async () => {
  const typing = async (
    text: string,
    failsAt: number,
    why: "refused" | "touchOff" = "refused",
  ) => {
    let sent = 0
    const next = () =>
      ++sent === failsAt
        ? Promise.reject(new NotDone(why, "no"))
        : Promise.resolve({ status: 200, body: {} })
    const simulator = new Simulator({
      get: next,
      pasteboard: next,
      ...unused,
      input: { ...unused.input, send: async () => void (await next()) },
      wait: () => Promise.resolve(),
      now: () => 0,
      run: "r",
    })
    return simulator
      .answer({ id: 1, ask: "type", text, byKeys: true })
      .catch((error: unknown) => error)
  }
  expect(await typing("ab", 1)).toMatchObject({ why: "refused" })
  expect(await typing("ab", 3)).toMatchObject({ why: "perhapsDone" })
  expect(await typing("aé", 3)).toMatchObject({ why: "perhapsDone" })
  expect(await typing("ab", 1, "touchOff")).toMatchObject({
    why: "touchOff",
    isBegun: false,
  })
  expect(await typing("ab", 3, "touchOff")).toMatchObject({
    why: "touchOff",
    isBegun: true,
  })
})

it("[SIM-007|test|keys] presses the delete and the return key", async () => {
  const { ask, done } = await helper()
  await ask({ ask: "press", button: "delete" })
  await ask({ ask: "press", button: "return" })
  expect(done()).toEqual([
    { input: 6, type: "down", usage: 0x2a },
    { input: 6, type: "up", usage: 0x2a },
    { input: 6, type: "down", usage: 0x28 },
    { input: 6, type: "up", usage: 0x28 },
  ])
})

it("[SIM-010|test|no-secret-refused] serves nobody without the run's secret, on a socket of this person's only", async () => {
  const { folder } = await helper()
  const made = readdirSync(folder).find((name) => name.startsWith("nessa-sim-"))!
  const status = await new Promise((resolve, reject) => {
    request(
      {
        socketPath: join(folder, made, "s"),
        path: `/sim/helper/${device}/ax/snapshot`,
        headers: { host: "localhost" },
      },
      (answer) => resolve(answer.statusCode),
    )
      .on("error", reject)
      .end()
  })
  expect(status).toBe(401)
})

it("[SIM-009|test|ends-with-nessa] ends and leaves nothing behind when its input closes", async () => {
  const { child, folder } = await helper()
  const code = new Promise((resolve) => child.on("exit", resolve))
  child.stdin?.end()
  expect(await code).toBe(0)
  expect(readdirSync(folder).filter((name) => name.startsWith("nessa-sim-"))).toEqual([])
  expect(existsSync(folder)).toBe(true)
})

const duo = "READY 1:1398x2034 3:2007x2853"

function handed({
  says = [duo],
  answer: first = "OK",
  screen = { width: 1_398, height: 2_034 },
}: {
  says?: readonly string[]
  answer?: string
  screen?: { width: number; height: number }
} = {}) {
  const shown = { screen, isOff: true }
  let answer = first
  const bySim: object[] = []
  const programs: { said: string[]; told: Parameters<Begin>[0]; isEnded: boolean }[] = []
  const begin: Begin = (told) => {
    const program = { said: [] as string[], told, isEnded: false }
    const first = says[programs.length] ?? duo
    programs.push(program)
    if (first) queueMicrotask(() => told.line(first))
    return {
      say: (line) => {
        program.said.push(line.trim())
        if (answer) queueMicrotask(() => told.line(answer))
      },
      end: () => {
        program.isEnded = true
      },
    }
  }
  let late: () => void = () => {}
  const own = new OwnHand(
    begin,
    () => new Promise((done) => (late = done)),
    9,
    async () => shown.screen,
  )
  const serveSim = {
    fold: notAsked,
    tell: notAsked,
    send: async (_: number, message: object) => {
      if (shown.isOff) throw new NotDone("touchOff", "switched off")
      bySim.push(message)
    },
  }
  const hands = new Hands(serveSim, own)
  return {
    hands,
    shown,
    bySim,
    programs,
    late: () => late(),
    serveSim,
    answer: (to: string) => (answer = to),
  }
}
const touch = (type: string, x = 0.5, y = 0.25, edge?: number) => ({ type, x, y, edge })

it("[SIM-023|test|goes-on] goes on with its own hand where serve-sim was refused, in the middle of a finger too", async () => {
  const { hands, shown, bySim, programs } = handed()
  shown.isOff = false
  await hands.send(touchKind, touch("begin"))
  expect(programs).toHaveLength(0)
  shown.isOff = true
  await hands.send(touchKind, touch("move", 0.5, 0.5))
  await hands.send(touchKind, touch("end", 0.5, 0.75))
  await hands.send(touchKind, touch("end"))
  shown.isOff = false
  await hands.send(keyKind, { type: "down", usage: 4 })
  await hands.send(buttonKind, { button: "lock" })
  await hands.send(buttonKind, { button: "home" })
  expect(programs.map(({ said }) => said)).toEqual([
    [
      "down 1 - 0.5 0.5",
      "up 1 - 0.5 0.75",
      "key down 7 4",
      "key down 12 48",
      "key up 12 48",
    ],
  ])
  expect(bySim).toEqual([touch("begin"), { button: "home" }])
})

it("[SIM-023|test|lit-screen] touches the screen that is lit, and lifts where it came down", async () => {
  const { hands, shown, programs } = handed()
  shown.screen = { width: 2_853, height: 2_007 }
  await hands.send(touchKind, touch("begin", 0.5, 1, 3))
  shown.screen = { width: 1_398, height: 2_034 }
  await hands.send(touchKind, touch("end", 0.5, 0.5, 3))
  await hands.send(touchKind, touch("begin"))
  expect(programs[0]?.said).toEqual([
    "down 3 b 0.5 1",
    "up 3 b 0.5 0.5",
    "down 1 - 0.5 0.25",
  ])
})

it("[SIM-023|test|ready] is ready only once the phone took the hand, and begins again after it let go", async () => {
  const refusing = handed({ says: ["ERROR this iOS has no screen"] })
  await expect(refusing.hands.ready(true)).rejects.toMatchObject({ why: "touchOff" })
  expect(refusing.programs[0]?.isEnded).toBe(true)
  await refusing.hands.ready(true)
  expect(refusing.programs).toHaveLength(2)
  refusing.programs[1]?.told.ended()
  await refusing.hands.send(touchKind, touch("begin"))
  expect(refusing.programs[2]?.said).toEqual(["down 1 - 0.5 0.25"])
  const silent = handed({ says: [""] })
  const opening = silent.hands.ready(true)
  silent.late()
  await expect(opening).rejects.toMatchObject({ why: "touchOff" })
  expect(silent.programs[0]?.isEnded).toBe(true)
  await silent.hands.ready(true)
  silent.programs[0]?.told.line(duo)
  silent.programs[0]?.told.ended()
  await silent.hands.send(touchKind, touch("begin"))
  await silent.hands.send(touchKind, touch("end"))
  expect(silent.programs).toHaveLength(2)
  expect(silent.programs[1]?.said).toEqual(["down 1 - 0.5 0.25", "up 1 - 0.5 0.25"])
  const none = new Hands(silent.serveSim, undefined)
  await expect(none.ready(true)).rejects.toMatchObject({ why: "touchOff" })
  await none.ready(false)
  await expect(none.send(touchKind, touch("begin"))).rejects.toMatchObject({
    why: "touchOff",
  })
})

it("[SIM-023|test|goes-on] says that a step may have been done when the phone let go in the middle of it", async () => {
  const { hands, programs } = handed({ answer: "" })
  await hands.ready(true)
  const sent = hands.send(touchKind, touch("begin"))
  await vi.waitFor(() => expect(programs[0]?.said).toHaveLength(1))
  programs[0]?.told.ended()
  await expect(sent).rejects.toMatchObject({ why: "perhapsDone" })
  const late = hands.send(touchKind, touch("begin"))
  await vi.waitFor(() => expect(programs).toHaveLength(2))
  await Promise.resolve()
  programs[1]?.told.ended()
  await expect(late).rejects.toMatchObject({ why: "notDone" })
})

it("[SIM-023|test|goes-on] holds on its own keyboard what serve-sim held, and says when a lift may be missing", async () => {
  const held = handed()
  held.shown.isOff = false
  await held.hands.send(keyKind, { type: "down", usage: 227 })
  held.shown.isOff = true
  await held.hands.send(keyKind, { type: "down", usage: 25 })
  await held.hands.send(keyKind, { type: "up", usage: 25 })
  await held.hands.send(keyKind, { type: "up", usage: 227 })
  expect(held.programs[0]?.said).toEqual([
    "key down 7 227",
    "key down 7 25",
    "key up 7 25",
    "key up 7 227",
  ])
  for (const [kind, down, up] of [
    [keyKind, { type: "down", usage: 40 }, { type: "up", usage: 40 }],
    [touchKind, touch("begin"), touch("end")],
  ] as const) {
    const { hands, shown, programs } = handed()
    shown.isOff = false
    await hands.send(kind, down)
    shown.isOff = true
    await expect(hands.send(kind, up)).rejects.toMatchObject({ why: "perhapsDone" })
    await hands.send(kind, down)
    expect(programs[0]?.said).toHaveLength(1)
  }
})

it("[SIM-023|test|ready] is not ready any more once the phone refused a step of it", async () => {
  const { hands, programs } = handed({ answer: "ERROR this iOS took no keyboard" })
  await hands.ready(true)
  const key = hands.send(keyKind, { type: "down", usage: 4 })
  await expect(key).rejects.toMatchObject({ why: "touchOff" })
  await expect(hands.ready(true)).rejects.toMatchObject({ why: "touchOff" })
  expect(programs[0]?.isEnded).toBe(true)
})

it("[SIM-023|test|ready] is ready again when a program that had taken steps lost the phone, or the next one takes them", async () => {
  const { hands, programs, answer } = handed()
  const tap = () => hands.send(touchKind, touch("begin"))
  await tap()
  answer("ERROR not taken")
  await expect(tap()).rejects.toMatchObject({ why: "touchOff" })
  await hands.ready(true)
  await expect(tap()).rejects.toMatchObject({ why: "touchOff" })
  await expect(hands.ready(true)).rejects.toMatchObject({ why: "touchOff" })
  answer("OK")
  await tap()
  await hands.ready(true)
  expect(programs.map(({ said }) => said.length)).toEqual([2, 1, 1])
})

it("[SIM-023|test|goes-on] says that the side button may have been pressed when only its lift was refused", async () => {
  const { hands, answer, programs } = handed()
  const press = () => hands.send(buttonKind, { button: "lock" })
  answer("ERROR not taken")
  await expect(press()).rejects.toMatchObject({ why: "touchOff", isBegun: false })
  answer("")
  const half = press()
  await vi.waitFor(() => expect(programs[1]?.said).toHaveLength(1))
  programs[1]?.told.line("OK")
  await vi.waitFor(() => expect(programs[1]?.said).toHaveLength(2))
  programs[1]?.told.line("ERROR not taken")
  await expect(half).rejects.toMatchObject({ why: "touchOff", isBegun: true })
})

it("[SIM-023|test|goes-on] ends the program that refused a lift, so nothing stays down", async () => {
  const { hands, programs, answer } = handed()
  await hands.send(touchKind, touch("begin"))
  answer("ERROR not taken")
  await expect(hands.send(touchKind, touch("end"))).rejects.toMatchObject({
    why: "touchOff",
  })
  expect(programs[0]?.isEnded).toBe(true)
  await hands.send(touchKind, touch("end"))
  answer("OK")
  await hands.send(touchKind, touch("begin"))
  expect(programs.map(({ said }) => said.length)).toEqual([2, 1])
})

it("[SIM-023|test|goes-on] holds no key that was let go or lost, and knows what went with a program", async () => {
  const key = (type: string, usage: number) => ({ type, usage })
  const lost = handed()
  lost.shown.isOff = false
  await lost.hands.send(keyKind, key("down", 42))
  const { send } = lost.serveSim
  lost.serveSim.send = async () => {
    throw new NotDone("perhapsDone", "the line closed")
  }
  await expect(lost.hands.send(keyKind, key("up", 42))).rejects.toThrow()
  lost.serveSim.send = send
  lost.shown.isOff = true
  await lost.hands.send(keyKind, key("down", 4))
  expect(lost.programs[0]?.said).toEqual(["key down 7 4"])

  const ended = handed()
  await ended.hands.send(keyKind, key("down", 227))
  await ended.hands.send(touchKind, touch("begin"))
  ended.programs[0]?.told.ended()
  await ended.hands.send(keyKind, key("down", 25))
  expect(ended.programs[1]?.said).toEqual(["key down 7 227", "key down 7 25"])
  const lift = ended.hands.send(touchKind, touch("end"))
  await expect(lift).rejects.toMatchObject({ why: "perhapsDone" })
  await ended.hands.send(touchKind, touch("end"))
  expect(ended.programs[1]?.said).toHaveLength(2)
})

it("[SIM-023|test|goes-on] puts a new finger down though the one before went with serve-sim", async () => {
  const { hands, shown, programs } = handed()
  const finger = new Finger({
    screen: async () => ({ ...shown.screen, orientation: "portrait" }),
    send: (each) => hands.send(touchKind, each),
    wait: () => new Promise(() => {}),
    now: () => 1_000,
  })
  shown.isOff = false
  await finger.step({ touch: "a", step: 0, at: { x: 0.5, y: 0.5 }, lifted: false })
  shown.isOff = true
  await finger.step({ touch: "b", step: 0, at: { x: 0.5, y: 0.25 }, lifted: false })
  expect(programs[0]?.said).toEqual(["down 1 - 0.5 0.25"])
})

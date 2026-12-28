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
import { tmpdir } from "node:os"
import { join } from "node:path"
import process from "node:process"
import type { Readable } from "node:stream"
import { createInterface } from "node:readline"

import { afterEach, expect, it } from "vitest"

import { NotDone } from "./asked"
import { Simulator, spotsAfter } from "./simulator"
import { edgeOf, turnIsKnown, uprightSpot } from "./turned"

const device = "4F2E1B6A-0000-4000-8000-000000000001"
const library = "crates/nessa-simulators-apple/tests/stand-in/serve-sim"
const shipped = "crates/nessa-simulators-apple/src/helper.mjs"
const ended: (() => void)[] = []

afterEach(() => {
  for (const end of ended.splice(0)) end()
})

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
  expect(await heard()).toEqual({
    ready: true,
    picture: { socket: expect.stringContaining(folder), request: expect.any(String) },
  })
  let id = 0
  return {
    child,
    folder,
    showing,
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
  expect(done()).toEqual([{ tapped: "@e2" }])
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
  expect(await ask(tap)).toMatchObject({ why: "notDone" })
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

it("[SIM-007|test|turned-elsewhere] touches nothing when how the phone is turned is not known", async () => {
  const { ask, done, showing } = await helper()
  const { ok } = (await ask({ ask: "describe" })) as {
    ok: { elements: { element: string }[] }
  }
  showing({ screen: { width: 800, height: 400 } })
  const at = { x: 0.25, y: 0.5 }
  for (const asked of [
    { ask: "tapSpot", at },
    { ask: "drag", from: at, to: at, milliseconds: 100 },
    { ask: "tapElement", element: ok.elements[1]!.element },
  ])
    expect(await ask(asked)).toMatchObject({ why: "refused" })
  expect(done()).toEqual([])
  const upright = { width: 1206, height: 2622 }
  const wide = { width: 800, height: 400 }
  expect(turnIsKnown({ ...upright, hingeDegrees: 90 }, wide)).toBe(true)
  expect(turnIsKnown({ width: 2622, height: 1206 }, wide)).toBe(true)
})

it("[SIM-007|test|no-accessibility] still touches the phone when what is on its screen can't be read", async () => {
  const { ask, done } = await helper({ blind: true })
  expect(await ask({ ask: "tapSpot", at: { x: 0.25, y: 0.5 } })).toEqual({
    ok: { at: { x: 0.25, y: 0.5 } },
  })
  expect(await ask({ ask: "describe" })).toMatchObject({
    why: "notDone",
    words: "Accessibility unavailable on this simulator.",
  })
  expect(done().map(({ type }) => type)).toEqual(["begin", "end"])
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
    post: () => Promise.reject(new Error("not asked")),
    pasteboard: () => Promise.reject(new Error("not asked")),
    input: {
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
  const typing = async (text: string, failsAt: number) => {
    let sent = 0
    const next = () =>
      ++sent === failsAt
        ? Promise.reject(new NotDone("refused", "no"))
        : Promise.resolve({ status: 200, body: {} })
    const simulator = new Simulator({
      get: next,
      post: next,
      pasteboard: next,
      input: { send: async () => void (await next()) },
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

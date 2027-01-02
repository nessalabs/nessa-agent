import { spawn } from "node:child_process"
import { randomBytes } from "node:crypto"
import { chmodSync, mkdtempSync, rmSync, writeSync } from "node:fs"
import { createServer, type IncomingMessage, type ServerResponse } from "node:http"
import type { Socket } from "node:net"
import { tmpdir } from "node:os"
import { join } from "node:path"
import process from "node:process"
import { createInterface } from "node:readline"
import { setTimeout as wait } from "node:timers/promises"
import { pathToFileURL } from "node:url"

import { NotDone, type Asked } from "./asked"
import { now } from "./composition/clock"
import { Hands } from "./hands"
import { OwnHand, type Begin } from "./own-hand"
import { Simulator, wanted } from "./simulator"
import { Poses, sendPicture } from "./picture"
import { poseOf, type Screen } from "./turned"
import { ask, headersOf, InputLine, rawGet } from "./wire"

interface Middleware {
  (asked: IncomingMessage, answer: ServerResponse, next: () => void): void
  handleUpgrade(asked: IncomingMessage, socket: Socket, head: Buffer): void
}

interface ServeSim {
  simMiddleware(options: {
    basePath: string
    device: string
    allowExec: boolean
    authToken: string
    requireTokenOnLoopback: boolean
    servesDevice: (device: string) => Promise<boolean>
  }): Middleware
}

const basePath = "/sim"
const picturePath = "/picture"

const answers = 3
const handMs = 20_000

function say(line: object) {
  let left = Buffer.from(`${JSON.stringify(line)}\n`)
  while (left.length > 0) left = left.subarray(writeSync(answers, left))
}

const handIn =
  (xcrun: string, device: string, program: string): Begin =>
  (told) => {
    const child = spawn(xcrun, ["simctl", "spawn", device, program], {
      stdio: ["pipe", "pipe", "ignore"],
    })
    createInterface({ input: child.stdout }).on("line", told.line)
    child.stdin.on("error", () => {})
    child.on("error", told.ended)
    child.on("close", told.ended)
    return {
      say: (line) => child.stdin.write(line),
      end: () => child.kill(),
    }
  }

interface Opened {
  readonly simulator: Simulator
  readonly picture: { readonly socket: string; readonly request: string }
}

interface Given {
  readonly library: string
  readonly device: string
  readonly xcrun: string
  readonly hand: string
  readonly folds: boolean
}

async function open({ library, device, xcrun, hand, folds }: Given): Promise<Opened> {
  const { simMiddleware } = (await import(
    pathToFileURL(join(library, "dist", "middleware.js")).href
  )) as ServeSim
  const secret = randomBytes(32).toString("base64url")
  const folder = mkdtempSync(join(tmpdir(), "nessa-sim-"))
  process.on("exit", () => rmSync(folder, { recursive: true, force: true }))
  const socketPath = join(folder, "s")
  const middleware = simMiddleware({
    basePath,
    device,
    allowExec: false,
    authToken: secret,
    requireTokenOnLoopback: true,
    servesDevice: async (asked) => asked === device,
  })
  const reach = { socketPath, secret }
  const helper = `${basePath}/helper/${encodeURIComponent(device)}`
  const poses = new Poses((ms) => wait(ms))
  const input = new InputLine(reach, `${helper}/ws`, (told) => {
    poses.hear(poseOf(told))
  })
  const own = hand
    ? new OwnHand(
        handIn(xcrun, device, hand),
        (ms) => wait(ms),
        handMs,
        async () => wanted<Screen>(await ask(reach, `${helper}/config`)),
      )
    : undefined
  const isPicture = ({ url, headers }: IncomingMessage) =>
    url === picturePath && headers.authorization === headersOf(reach).authorization
  const server = createServer((asked, answer) => {
    if (isPicture(asked)) {
      void input.open().catch(() => {})
      return sendPicture(
        answer,
        reach,
        { video: `${helper}/stream.avcc`, stills: `${helper}/stream.mjpeg` },
        poses,
      )
    }
    middleware(asked, answer, () => {
      answer.writeHead(404)
      answer.end()
    })
  })
  server.on("upgrade", (asked, socket: Socket, head) =>
    middleware.handleUpgrade(asked, socket, head),
  )
  await new Promise<void>((done, failed) => {
    server.on("error", failed)
    server.listen(socketPath, done)
  })
  chmodSync(socketPath, 0o600)
  const simulator = new Simulator({
    get: (path) => ask(reach, `${helper}${path}`),
    pasteboard: (sent) =>
      ask(reach, `${basePath}/pasteboard?device=${encodeURIComponent(device)}`, sent),
    input: new Hands(input, own),
    poses,
    wait: (ms) => wait(ms),
    now,
    folds,
    run: randomBytes(4).toString("hex"),
  })
  return {
    simulator,
    picture: { socket: socketPath, request: rawGet(reach, picturePath) },
  }
}

async function answered(simulator: Simulator, asked: Asked): Promise<object> {
  try {
    return { id: asked.id, ok: (await simulator.answer(asked)) ?? {} }
  } catch (error) {
    return {
      id: asked.id,
      why: error instanceof NotDone ? error.why : "perhapsDone",
      ...(error instanceof NotDone && error.isBegun ? { begun: true } : {}),
      words: error instanceof Error ? error.message : String(error),
    }
  }
}

const [library = "", device = "", xcrun = "", hand = "", folds = ""] =
  process.argv.slice(2)
const lines = createInterface({ input: process.stdin })
lines.on("close", () => process.exit(0))
const opened = open({ library, device, xcrun, hand, folds: folds !== "" })
opened.then(
  ({ picture }) => say({ ready: true, picture }),
  (error: unknown) => {
    say({ ready: false, words: error instanceof Error ? error.message : String(error) })
    process.exitCode = 1
    lines.close()
  },
)
lines.on("line", (line) => {
  const asked = JSON.parse(line) as Asked
  void opened.then(({ simulator }) => answered(simulator, asked)).then(say, () => {})
})

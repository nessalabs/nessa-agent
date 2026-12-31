import { request, type IncomingMessage, type ServerResponse } from "node:http"

import { headersOf, type Reach } from "./wire"
import type { Pose, Turn } from "./turned"

const stillKind = 4
const poseKind = 5
const headBytes = 4

function packetOf(kind: number, bytes: Buffer): Buffer {
  const head = Buffer.alloc(headBytes + 1)
  head.writeUInt32BE(bytes.length + 1)
  head[headBytes] = kind
  return Buffer.concat([head, bytes])
}

const silentMs = 1_000

export class Poses {
  #now: Pose | undefined
  #last: Pose | undefined
  #sideways: Turn | undefined
  #heard = 0
  #asking = 0
  readonly #told = new Set<() => void>()

  constructor(readonly wait: (ms: number) => Promise<unknown>) {}

  get now(): Pose | undefined {
    return this.#now
  }

  get sideways(): Turn | undefined {
    return this.#sideways
  }

  hear(pose: Pose | undefined) {
    if (!pose) return
    if (pose.orientation.startsWith("landscape")) this.#sideways = pose.turn
    this.#last = pose
    this.#heard += 1
    const hinge = this.#now?.hinge
    this.#tell(this.#asking > 0 && hinge !== undefined ? { ...pose, hinge } : pose)
  }

  async folding(fold: () => Promise<void>) {
    this.#asking += 1
    try {
      await fold()
    } finally {
      this.#asking -= 1
      const heard = this.#heard
      void this.wait(silentMs).then(() => {
        if (heard === this.#heard && this.#last) this.#tell(this.#last)
      })
    }
  }

  watch(tell: () => void): () => void {
    this.#told.add(tell)
    return () => this.#told.delete(tell)
  }

  #tell(pose: Pose) {
    if (JSON.stringify(pose) === JSON.stringify(this.#now)) return
    this.#now = pose
    for (const tell of this.#told) tell()
  }
}

export class Packets {
  #head = Buffer.alloc(0)
  #left = 0

  get isBetween(): boolean {
    return this.#left === 0 && this.#head.length === 0
  }

  next(bytes: Buffer): number {
    if (this.#left === 0) {
      const taken = Math.min(headBytes - this.#head.length, bytes.length)
      this.#head = Buffer.concat([this.#head, bytes.subarray(0, taken)])
      if (this.#head.length === headBytes) {
        this.#left = this.#head.readUInt32BE()
        this.#head = Buffer.alloc(0)
      }
      return taken
    }
    const taken = Math.min(this.#left, bytes.length)
    this.#left -= taken
    return taken
  }
}

const headEnd = "\r\n\r\n"
const mostHead = 16 * 1024

export class Stills {
  #head = Buffer.alloc(0)
  #still: Buffer | undefined
  #filled = 0

  next(bytes: Buffer): Buffer[] {
    const whole: Buffer[] = []
    for (let left = bytes; left.length > 0;) {
      if (!this.#still) {
        left = this.#begin(left)
        continue
      }
      const taken = left.copy(this.#still, this.#filled)
      this.#filled += taken
      left = left.subarray(taken)
      if (this.#filled < this.#still.length) continue
      whole.push(this.#still)
      this.#still = undefined
    }
    return whole
  }

  #begin(bytes: Buffer): Buffer {
    const head = Buffer.concat([this.#head, bytes])
    const end = head.indexOf(headEnd)
    if (end < 0) {
      if (head.length > mostHead) throw new Error("a picture without a length")
      this.#head = head
      return Buffer.alloc(0)
    }
    const said = /content-length: *(\d+)/i.exec(head.toString("latin1", 0, end))
    if (!said) throw new Error("a picture without a length")
    this.#head = Buffer.alloc(0)
    this.#still = Buffer.alloc(Number(said[1]))
    this.#filled = 0
    return head.subarray(end + headEnd.length)
  }
}

const room = (answer: ServerResponse) =>
  new Promise<void>((done) => {
    const over = () => {
      answer.off("drain", over)
      answer.off("close", over)
      done()
    }
    answer.on("drain", over)
    answer.on("close", over)
  })

export interface PicturePaths {
  readonly video: string
  readonly stills: string
}

export function sendPicture(
  answer: ServerResponse,
  reach: Reach,
  paths: PicturePaths,
  poses: Poses,
) {
  const packets = new Packets()
  let told: Pose | undefined
  let leave = () => {}
  answer.on("close", () => leave())
  const folds = () => poses.now?.hinge !== undefined
  const tell = () => {
    if (!answer.headersSent || !packets.isBetween) return
    if (!poses.now || poses.now === told) return
    told = poses.now
    answer.write(packetOf(poseKind, Buffer.from(JSON.stringify(told))))
  }
  const write = async (bytes: Buffer) => {
    if (!answer.write(bytes)) await room(answer)
  }
  const open = (path: string) =>
    new Promise<IncomingMessage>((done, failed) => {
      const asked = request({
        socketPath: reach.socketPath,
        path,
        headers: { ...headersOf(reach), host: "localhost" },
      })
      leave = () => asked.destroy()
      asked.on("error", failed)
      asked.on("response", done)
      asked.end()
    })
  const begin = async (path: string) => {
    const picture = await open(path)
    if (answer.headersSent) return picture.statusCode === 200 ? picture : undefined
    const isRefused = picture.statusCode !== 200
    answer.writeHead(picture.statusCode ?? 502, {
      "content-type": isRefused
        ? (picture.headers["content-type"] ?? "application/octet-stream")
        : "application/octet-stream",
    })
    if (!isRefused) {
      tell()
      return picture
    }
    for await (const chunk of picture as AsyncIterable<Buffer>) await write(chunk)
    return undefined
  }
  const sendVideo = async () => {
    const picture = await begin(paths.video)
    if (!picture) return
    const forget = poses.watch(() => {
      if (folds() && packets.isBetween) picture.destroy()
    })
    try {
      for await (const chunk of picture as AsyncIterable<Buffer>) {
        for (let left = chunk; left.length > 0;) {
          if (answer.destroyed || (folds() && packets.isBetween)) return
          const taken = packets.next(left)
          const written = write(left.subarray(0, taken))
          left = left.subarray(taken)
          tell()
          await written
        }
      }
    } catch (error) {
      if (!folds() || !packets.isBetween) throw error
    } finally {
      forget()
    }
  }
  const sendStills = async () => {
    const picture = await begin(paths.stills)
    if (!picture) return
    const stills = new Stills()
    let last: Buffer | undefined
    for await (const chunk of picture as AsyncIterable<Buffer>) {
      for (const still of stills.next(chunk)) {
        if (answer.destroyed) return
        if (last?.equals(still)) continue
        last = still
        await write(packetOf(stillKind, still))
      }
    }
  }
  const send = async () => {
    if (!folds()) await sendVideo()
    if (folds() && !answer.destroyed && isGoing()) await sendStills()
  }
  const isGoing = () => !answer.headersSent || answer.statusCode === 200
  const forget = poses.watch(tell)
  send()
    .catch(() => {})
    .finally(() => {
      forget()
      if (answer.headersSent) answer.end()
      else answer.destroy()
    })
}

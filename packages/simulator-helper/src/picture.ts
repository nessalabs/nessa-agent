import { request, type ServerResponse } from "node:http"

import { headersOf, type Reach } from "./wire"
import type { Pose } from "./turned"

const poseKind = 5
const headBytes = 4

function packetOf(pose: Pose): Buffer {
  const told = Buffer.from(JSON.stringify(pose))
  const head = Buffer.alloc(headBytes + 1)
  head.writeUInt32BE(told.length + 1)
  head[headBytes] = poseKind
  return Buffer.concat([head, told])
}

export class Poses {
  #now: Pose | undefined
  readonly #told = new Set<() => void>()

  get now(): Pose | undefined {
    return this.#now
  }

  hear(pose: Pose | undefined) {
    if (!pose || JSON.stringify(pose) === JSON.stringify(this.#now)) return
    this.#now = pose
    for (const tell of this.#told) tell()
  }

  watch(tell: () => void): () => void {
    this.#told.add(tell)
    return () => this.#told.delete(tell)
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

export function sendPicture(
  answer: ServerResponse,
  reach: Reach,
  path: string,
  poses: Poses,
) {
  const asked = request({
    socketPath: reach.socketPath,
    path,
    headers: { ...headersOf(reach), host: "localhost" },
  })
  asked.on("error", () => answer.destroy())
  asked.on("response", (picture) => {
    answer.writeHead(picture.statusCode ?? 502, {
      "content-type": picture.headers["content-type"] ?? "application/octet-stream",
    })
    if (picture.statusCode !== 200) return void picture.pipe(answer)
    const packets = new Packets()
    let told: Pose | undefined
    const tell = () => {
      if (!packets.isBetween || !poses.now || poses.now === told) return
      told = poses.now
      answer.write(packetOf(told))
    }
    const forget = poses.watch(tell)
    const send = async () => {
      tell()
      for await (const chunk of picture as AsyncIterable<Buffer>) {
        for (let left = chunk; left.length > 0;) {
          const taken = packets.next(left)
          const isRoom = answer.write(left.subarray(0, taken))
          left = left.subarray(taken)
          tell()
          if (!isRoom) await room(answer)
          if (answer.destroyed) return
        }
      }
    }
    send()
      .catch(() => {})
      .finally(() => {
        forget()
        answer.end()
      })
  })
  answer.on("close", () => asked.destroy())
  asked.end()
}

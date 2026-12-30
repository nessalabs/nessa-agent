import { request } from "node:http"
import { text } from "node:stream/consumers"

import { WebSocket } from "ws"

import { NotDone } from "./asked"

export interface Reach {
  readonly socketPath: string
  readonly secret: string
}

export interface Reply {
  readonly status: number
  readonly body: unknown
}

const headersOf = ({ secret }: Reach) => ({ authorization: `Bearer ${secret}` })

export const rawGet = (reach: Reach, path: string) =>
  [
    `GET ${path} HTTP/1.0`,
    "host: localhost",
    ...Object.entries(headersOf(reach)).map(([name, value]) => `${name}: ${value}`),
    "\r\n",
  ].join("\r\n")

export function ask(reach: Reach, path: string, sent?: object): Promise<Reply> {
  return new Promise((resolve, reject) => {
    const outgoing = request(
      {
        socketPath: reach.socketPath,
        path,
        method: sent === undefined ? "GET" : "POST",
        headers: {
          ...headersOf(reach),
          host: "localhost",
          ...(sent === undefined ? {} : { "content-type": "application/json" }),
        },
      },
      (answer) => {
        text(answer).then((raw) => {
          try {
            resolve({ status: answer.statusCode ?? 0, body: JSON.parse(raw) as unknown })
          } catch {
            resolve({ status: answer.statusCode ?? 0, body: raw })
          }
        }, reject)
      },
    )
    outgoing.on("error", reject)
    outgoing.end(sent === undefined ? undefined : JSON.stringify(sent))
  })
}

const acknowledged = 0x84

export interface Input {
  send(kind: number, message: object): Promise<void>
}

export class InputLine implements Input {
  #socket: Promise<WebSocket> | undefined
  #next = 1
  readonly #waiting = new Map<
    number,
    { done: () => void; failed: (error: NotDone) => void }
  >()

  constructor(
    readonly reach: Reach,
    readonly path: string,
  ) {}

  async send(kind: number, message: object): Promise<void> {
    const socket = await this.#open()
    const ack = this.#next++
    await new Promise<void>((done, failed) => {
      this.#waiting.set(ack, { done, failed })
      const frame = Buffer.concat([
        Buffer.from([kind]),
        Buffer.from(JSON.stringify({ ...message, ack })),
      ])
      socket.send(frame, (error) => {
        if (error) this.#settle(ack, new NotDone("perhapsDone", error.message))
      })
    })
  }

  #settle(ack: number, error?: NotDone) {
    const held = this.#waiting.get(ack)
    this.#waiting.delete(ack)
    if (error) held?.failed(error)
    else held?.done()
  }

  #open(): Promise<WebSocket> {
    this.#socket ??= new Promise<WebSocket>((resolve, reject) => {
      const { socketPath } = this.reach
      const socket = new WebSocket(`ws+unix:${socketPath}:${this.path}`, {
        headers: headersOf(this.reach),
      })
      socket.on("open", () => resolve(socket))
      socket.on("error", (error) => {
        this.#closed(error.message)
        reject(new NotDone("notDone", error.message))
      })
      socket.on("close", () => this.#closed("the input line closed"))
      socket.on("message", (data: Buffer) => this.#heard(data))
    })
    return this.#socket
  }

  #heard(data: Buffer) {
    if (data[0] !== acknowledged) return
    const { ack, ok, error } = JSON.parse(data.subarray(1).toString()) as {
      ack: number
      ok: boolean
      error?: string
    }
    this.#settle(
      ack,
      ok
        ? undefined
        : error === undefined
          ? new NotDone("notDone", "the simulator did not take the input")
          : new NotDone("touchOff", error),
    )
  }

  #closed(reason: string) {
    this.#socket = undefined
    for (const ack of [...this.#waiting.keys()])
      this.#settle(ack, new NotDone("perhapsDone", reason))
  }
}

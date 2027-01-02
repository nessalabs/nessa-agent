import { request } from "node:http"
import { text } from "node:stream/consumers"

import { WebSocket } from "ws"

import { NotDone } from "./asked"
import type { Screen } from "./turned"

export interface Reach {
  readonly socketPath: string
  readonly secret: string
}

export interface Reply {
  readonly status: number
  readonly body: unknown
}

export const headersOf = ({ secret }: Reach) => ({ authorization: `Bearer ${secret}` })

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

export const touchKind = 0x03
export const buttonKind = 0x04
export const keyKind = 0x06
export const turnKind = 0x07
const acknowledged = 0x84
const screenKind = 0x82
export const foldKind = 0x0e

export interface Input {
  send(kind: number, message: object): Promise<void>
  fold(degrees: number): Promise<void>
  tell(kind: number, message: object): Promise<void>
}

const framed = (kind: number, message: object) =>
  Buffer.concat([Buffer.from([kind]), Buffer.from(JSON.stringify(message))])

interface Waiting {
  readonly done: () => void
  readonly failed: (error: NotDone) => void
}

export class InputLine implements Input {
  #socket: Promise<WebSocket> | undefined
  #next = 1
  readonly #waiting = new Map<number, Waiting>()
  readonly #folding: Waiting[] = []

  constructor(
    readonly reach: Reach,
    readonly path: string,
    readonly onScreen: (screen: Screen) => void,
  ) {}

  async open(): Promise<void> {
    await this.#open()
  }

  async tell(kind: number, message: object): Promise<void> {
    const socket = await this.#open()
    await new Promise<void>((done, failed) => {
      socket.send(framed(kind, message), (error) => {
        if (error) failed(new NotDone("perhapsDone", error.message))
        else done()
      })
    })
  }

  async fold(degrees: number): Promise<void> {
    const socket = await this.#open()
    await new Promise<void>((done, failed) => {
      this.#folding.push({ done, failed })
      socket.send(framed(foldKind, { hinge: degrees }))
    })
  }

  async send(kind: number, message: object): Promise<void> {
    const socket = await this.#open()
    const ack = this.#next++
    await new Promise<void>((done, failed) => {
      this.#waiting.set(ack, { done, failed })
      socket.send(framed(kind, { ...message, ack }), (error) => {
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
    const told = () => JSON.parse(data.subarray(1).toString()) as unknown
    if (data[0] === screenKind) return this.onScreen(told() as Screen)
    if (data[0] === foldKind) {
      const fold = this.#folding.shift()
      if ((told() as { ok: boolean }).ok) fold?.done()
      else fold?.failed(new NotDone("refused", "This phone didn’t fold"))
      return
    }
    if (data[0] !== acknowledged) return
    const { ack, ok, error } = told() as {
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
    for (const fold of this.#folding.splice(0))
      fold.failed(new NotDone("perhapsDone", reason))
    for (const ack of [...this.#waiting.keys()])
      this.#settle(ack, new NotDone("perhapsDone", reason))
  }
}

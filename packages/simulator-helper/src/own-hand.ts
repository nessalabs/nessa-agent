import { NotDone } from "./asked"
import type { Screen } from "./turned"

export interface Program {
  readonly say: (line: string) => void
  readonly end: () => void
}

export type Begin = (told: {
  readonly line: (line: string) => void
  readonly ended: () => void
}) => Program

interface Display {
  readonly id: string
  readonly size: readonly [number, number]
}

interface Opened {
  readonly program: Program
  readonly displays: readonly Display[]
  readonly waiting: Waiting[]
  down?: string | undefined
}

interface Waiting {
  readonly done: () => void
  readonly failed: (error: NotDone) => void
}

interface Touched {
  readonly type: string
  readonly x: number
  readonly y: number
  readonly edge?: number
}

export const consumerPage = 0x0c
export const keyboardPage = 0x07
const edgeNames = ["-", "l", "t", "b", "r"]
const steps: ReadonlyMap<string, string> = new Map([
  ["begin", "down"],
  ["move", "move"],
  ["end", "up"],
])

const sizeOf = (width: number, height: number): readonly [number, number] => [
  Math.min(width, height),
  Math.max(width, height),
]

const displaysIn = (line: string): readonly Display[] =>
  [...line.matchAll(/ (\d+):(\d+)x(\d+)/g)].map(([, id = "", width, height]) => ({
    id,
    size: sizeOf(Number(width), Number(height)),
  }))

const off = (words: string) => new NotDone("touchOff", words)

export class OwnHand {
  #opened: Promise<Opened> | undefined

  constructor(
    private readonly begin: Begin,
    private readonly wait: (ms: number) => Promise<void>,
    private readonly openMs: number,
  ) {}

  async ready(): Promise<void> {
    await this.#open()
  }

  async touch({ type, x, y, edge = 0 }: Touched, screen: Screen | undefined) {
    const opened = await this.#open()
    const held = opened.down
    if (type === "end" && held === undefined) return
    const display = held ?? displayOf(opened.displays, screen)
    const step = held === undefined ? "down" : steps.get(type)
    await this.#say(opened, `${step} ${display} ${edgeNames[edge] ?? "-"} ${x} ${y}`)
    opened.down = type === "end" ? undefined : display
  }

  async key(way: string, page: number, usage: number): Promise<void> {
    await this.#say(await this.#open(), `key ${way} ${page} ${usage}`)
  }

  #say(opened: Opened, line: string): Promise<void> {
    return new Promise((done, failed) => {
      opened.waiting.push({ done, failed })
      opened.program.say(`${line}\n`)
    })
  }

  #open(): Promise<Opened> {
    const opening = (this.#opened ??= this.#begun())
    opening.catch(() => {
      if (this.#opened === opening) this.#opened = undefined
    })
    return opening
  }

  #begun(): Promise<Opened> {
    return new Promise((resolve, reject) => {
      const waiting: Waiting[] = []
      let isReady = false
      const over = (words: string) => {
        reject(off(words))
        for (const each of waiting.splice(0))
          each.failed(new NotDone("perhapsDone", words))
        if (isReady) this.#opened = undefined
      }
      const program = this.begin({
        line: (line) => {
          const isWell = !line.startsWith("ERROR ")
          if (isReady) {
            const next = waiting.shift()
            return isWell ? next?.done() : next?.failed(off(line.slice(6)))
          }
          const displays = line.startsWith("READY") ? displaysIn(line) : []
          if (displays.length === 0) {
            program.end()
            return over(isWell ? "the phone took no touch screen" : line.slice(6))
          }
          isReady = true
          resolve({ program, displays, waiting })
        },
        ended: () => over("the phone let go of the touch screen"),
      })
      void this.wait(this.openMs).then(() => {
        if (isReady) return
        program.end()
        over("the phone’s touch screen did not start in time")
      })
    })
  }
}

function displayOf(displays: readonly Display[], screen: Screen | undefined): string {
  const [first] = displays
  if (!screen || !first || displays.length === 1) return first?.id ?? "1"
  const [width, height] = sizeOf(screen.width, screen.height)
  const away = ({ size: [wide, high] }: Display) =>
    Math.abs(wide - width) + Math.abs(high - height)
  return displays.reduce((near, each) => (away(each) < away(near) ? each : near)).id
}

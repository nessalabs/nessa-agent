import { NotDone } from "./asked"
import { edges, type Screen } from "./turned"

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
  readonly isOver: () => boolean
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
const edgeNames: ReadonlyMap<number, string> = new Map([
  [edges.left, "l"],
  [edges.top, "t"],
  [edges.bottom, "b"],
  [edges.right, "r"],
])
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

const letGo = "the phone let go of the touch screen"
const off = (words: string) => new NotDone("touchOff", words)

export class OwnHand {
  #opened: Promise<Opened> | undefined
  #refused: NotDone | undefined

  constructor(
    private readonly begin: Begin,
    private readonly wait: (ms: number) => Promise<void>,
    private readonly openMs: number,
    private readonly lit: () => Promise<Screen>,
  ) {}

  async ready(): Promise<void> {
    if (this.#refused) throw this.#refused
    await this.#open()
  }

  async touch({ type, x, y, edge = 0 }: Touched) {
    const opened = await this.#open()
    const held = opened.down
    if (type === "end" && held === undefined) return
    const display = held ?? (await this.#display(opened.displays))
    const step = held === undefined ? "down" : steps.get(type)
    await this.#say(opened, `${step} ${display} ${edgeNames.get(edge) ?? "-"} ${x} ${y}`)
    opened.down = type === "end" ? undefined : display
  }

  async key(way: string, page: number, usage: number): Promise<void> {
    await this.#say(await this.#open(), `key ${way} ${page} ${usage}`)
  }

  async #display(displays: readonly Display[]): Promise<string> {
    const [first] = displays
    if (first && displays.length === 1) return first.id
    return nearest(displays, await this.lit())
  }

  #say(opened: Opened, line: string): Promise<void> {
    return new Promise((done, failed) => {
      if (opened.isOver()) return failed(new NotDone("notDone", letGo))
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
      let isOver = false
      const over = (words: string) => {
        if (isOver) return
        isOver = true
        reject(off(words))
        for (const each of waiting.splice(0))
          each.failed(new NotDone("perhapsDone", words))
        if (isReady) this.#opened = undefined
      }
      const program = this.begin({
        line: (line) => {
          if (isOver) return
          const isWell = !line.startsWith("ERROR ")
          if (isReady) {
            const next = waiting.shift()
            if (isWell) return next?.done()
            this.#refused = off(line.slice(6))
            return next?.failed(this.#refused)
          }
          const displays = line.startsWith("READY") ? displaysIn(line) : []
          if (displays.length === 0) {
            program.end()
            return over(isWell ? "the phone took no touch screen" : line.slice(6))
          }
          isReady = true
          resolve({ program, displays, waiting, isOver: () => isOver })
        },
        ended: () => over(letGo),
      })
      void this.wait(this.openMs).then(() => {
        if (isReady || isOver) return
        program.end()
        over("the phone’s touch screen did not start in time")
      })
    })
  }
}

function nearest(displays: readonly Display[], screen: Screen): string {
  const [width, height] = sizeOf(screen.width, screen.height)
  const away = ({ size: [wide, high] }: Display) =>
    Math.abs(wide - width) + Math.abs(high - height)
  return displays.reduce((near, each) => (away(each) < away(near) ? each : near)).id
}

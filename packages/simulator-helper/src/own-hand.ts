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

interface Waiting {
  readonly done: () => void
  readonly failed: (error: NotDone) => void
}

export interface Touched {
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

const sizeOf = (width: number, height: number): readonly [number, number] => [
  Math.min(width, height),
  Math.max(width, height),
]

const displaysIn = (line: string): readonly Display[] =>
  [...line.matchAll(/ (\d+):(\d+)x(\d+)/g)].map(([, id = "", width, height]) => ({
    id,
    size: sizeOf(Number(width), Number(height)),
  }))

const notTaken = "not taken"
const letGo = "the phone let go of the touch screen"
const off = (words: string) => new NotDone("touchOff", words)

export class Session {
  readonly #waiting: Waiting[] = []
  #isOver = false
  #display: string | undefined

  constructor(
    private readonly program: Program,
    private readonly displays: readonly Display[],
    private readonly lit: () => Promise<Screen>,
  ) {}

  async down(touched: Touched): Promise<void> {
    this.#display = await this.#lit()
    await this.#touch("down", this.#display, touched)
  }

  move(touched: Touched): Promise<void> {
    return this.#touch("move", this.#display, touched)
  }

  up(touched: Touched): Promise<void> {
    return this.#touch("up", this.#display, touched)
  }

  key(way: string, page: number, usage: number): Promise<void> {
    return this.#say(`key ${way} ${page} ${usage}`)
  }

  answered(refused: NotDone | undefined) {
    const next = this.#waiting.shift()
    return refused ? next?.failed(refused) : next?.done()
  }

  over() {
    this.#isOver = true
    for (const each of this.#waiting.splice(0))
      each.failed(new NotDone("perhapsDone", letGo))
  }

  #touch(way: string, display = "1", { x, y, edge = 0 }: Touched): Promise<void> {
    return this.#say(`${way} ${display} ${edgeNames.get(edge) ?? "-"} ${x} ${y}`)
  }

  async #lit(): Promise<string | undefined> {
    if (this.displays.length === 1) return this.displays[0]?.id
    try {
      return nearest(this.displays, await this.lit())
    } catch (error) {
      if (error instanceof NotDone) throw error
      throw new NotDone("notDone", "the phone did not say which screen is lit")
    }
  }

  #say(line: string): Promise<void> {
    return new Promise((done, failed) => {
      if (this.#isOver) return failed(new NotDone("notDone", letGo))
      this.#waiting.push({ done, failed })
      this.program.say(`${line}\n`)
    })
  }
}

export class OwnHand {
  #opened: Promise<Session> | undefined
  #refused: NotDone | undefined

  constructor(
    private readonly begin: Begin,
    private readonly wait: (ms: number) => Promise<void>,
    private readonly openMs: number,
    private readonly lit: () => Promise<Screen>,
  ) {}

  async ready(): Promise<void> {
    if (this.#refused) throw this.#refused
    await this.open()
  }

  open(): Promise<Session> {
    const opening = (this.#opened ??= this.#begun())
    opening.catch(() => {
      if (this.#opened === opening) this.#opened = undefined
    })
    return opening
  }

  #begun(): Promise<Session> {
    return new Promise((resolve, reject) => {
      let session: Session | undefined
      let isOver = false
      let hasTaken = false
      const over = (words: string) => {
        if (isOver) return
        isOver = true
        reject(off(words))
        session?.over()
        if (session) this.#opened = undefined
      }
      const program = this.begin({
        line: (line) => {
          if (isOver) return
          const error = line.startsWith("ERROR ") ? off(line.slice(6)) : undefined
          if (session) {
            session.answered(error)
            if (!error) {
              hasTaken = true
              this.#refused = undefined
              return
            }
            if (!hasTaken || error.message !== notTaken) this.#refused = error
            program.end()
            return over(letGo)
          }
          const displays = line.startsWith("READY") ? displaysIn(line) : []
          if (displays.length === 0) {
            program.end()
            return over(error?.message ?? "the phone took no touch screen")
          }
          session = new Session(program, displays, this.lit)
          resolve(session)
        },
        ended: () => over(letGo),
      })
      void this.wait(this.openMs).then(() => {
        if (session || isOver) return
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

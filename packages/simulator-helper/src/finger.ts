import { NotDone, wordsOf, type Asked, type Spot } from "./asked"
import { edgeOf, uprightSpot, type Screen } from "./turned"

type Step = Omit<Extract<Asked, { ask: "touch" }>, "id" | "ask">

export const tapMs = 40
const heldMs = 250
const movedBy = 0.01
export const quietMs = 3_000
export const mostKnown = 256

export interface Hand {
  readonly screen: () => Promise<Screen>
  readonly send: (touch: object) => Promise<void>
  readonly wait: (ms: number) => Promise<void>
  readonly now: () => number
}

interface Held {
  readonly touch: string
  readonly screen: Screen
  readonly began: number
  readonly first: Spot
  step: number
  at: Spot
  edge?: number | undefined
  down?: Promise<void>
  downAt?: number
  isLeft?: boolean
}

const mayBeDown = (error: unknown) =>
  !(error instanceof NotDone) || error.why === "perhapsDone"

const isFar = (from: Spot, to: Spot) =>
  Math.hypot(to.x - from.x, to.y - from.y) >= movedBy

export class Finger {
  #held: Held | undefined
  #left: Held | undefined
  #lifting: Promise<void> | undefined
  readonly #known = new Set<string>()

  constructor(private readonly hand: Hand) {}

  async step({ touch, step, at, lifted }: Step): Promise<undefined> {
    const held = step === 0 ? await this.#begin(touch, at) : this.#held
    if (held?.touch !== touch || (step > 0 && step <= held.step)) return
    held.step = step
    try {
      await this.#move(held, at, lifted)
      if (lifted) return await this.#end(held)
    } catch (error) {
      const isDown = held.downAt !== undefined
      await this.lift().catch(() => {})
      const isOff = error instanceof NotDone && error.why === "touchOff"
      throw isDown && !isOff ? new NotDone("perhapsDone", wordsOf(error)) : error
    }
    void this.#liftWhenQuiet(held)
  }

  lift(): Promise<void> {
    const held = this.#held
    this.#held = undefined
    const lifted = this.#liftAfter(this.#lifting, held)
    this.#lifting = lifted.catch(() => {})
    return lifted
  }

  async #liftAfter(
    before: Promise<void> | undefined,
    last: Held | undefined,
  ): Promise<void> {
    await before
    const held = last ?? this.#left
    this.#left = undefined
    await held?.down?.catch(() => {})
    if (held?.downAt === undefined) return
    try {
      await this.#tell(held, "end")
    } catch (error) {
      if (held.isLeft) return
      held.isLeft = true
      this.#left = held
      throw error
    }
  }

  async #begin(touch: string, first: Spot): Promise<Held | undefined> {
    if (this.#known.has(touch)) return undefined
    const { screen, now } = this.hand
    await this.lift()
    const shown = await screen()
    while (this.#held) await this.lift()
    this.#learn(touch)
    this.#held = { screen: shown, began: now(), touch, first, at: first, step: 0 }
    return this.#held
  }

  #learn(touch: string) {
    this.#known.add(touch)
    const [oldest] = this.#known
    if (oldest !== undefined && this.#known.size > mostKnown) this.#known.delete(oldest)
  }

  async #move(held: Held, at: Spot, lifted: boolean): Promise<void> {
    if (held.down === undefined) {
      const edge = edgeOf(held.screen, held.first)
      const isDrag = isFar(held.first, at)
      if (edge && !isDrag && !lifted) {
        if (held.step === 0) void this.#downLater(held, edge)
        return
      }
      held.down = this.#down(held, isDrag ? edge : undefined)
    }
    await held.down
    if (held.at.x === at.x && held.at.y === at.y) return
    await this.#tell({ ...held, at }, "move")
    held.at = at
  }

  async #down(held: Held, edge: number | undefined): Promise<void> {
    held.edge = edge
    try {
      await this.#tell(held, "begin")
    } catch (error) {
      if (mayBeDown(error)) held.downAt = this.hand.now()
      throw error
    }
    held.downAt = this.hand.now()
  }

  async #downLater(held: Held, edge: number): Promise<void> {
    await this.hand.wait(heldMs)
    if (this.#held !== held || held.down) return
    held.down = this.#down(held, edge)
    await held.down.catch(() => {})
  }

  async #end(held: Held): Promise<undefined> {
    const early = tapMs - (this.hand.now() - (held.downAt ?? held.began))
    if (early > 0) await this.hand.wait(early)
    if (this.#held === held) await this.lift()
  }

  async #liftWhenQuiet(held: Held): Promise<void> {
    const { step } = held
    await this.hand.wait(quietMs)
    if (this.#held === held && held.step === step) await this.lift().catch(() => {})
  }

  #tell({ screen, at, edge }: Held, type: string): Promise<void> {
    return this.hand.send({
      type,
      ...uprightSpot(screen, at),
      ...(edge ? { edge } : {}),
    })
  }
}

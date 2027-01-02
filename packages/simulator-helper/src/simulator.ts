import {
  halfDone,
  NotDone,
  type Asked,
  type Element,
  type PhoneButton,
  type Spot,
} from "./asked"
import { Finger, tapMs } from "./finger"
import { typedByKeys, type Key } from "./us-keyboard"
import type { Poses } from "./picture"
import { appTurnOf, seenAt, type Box, type Reading, type Shown } from "./seen"
import { edgeOf, uprightSpot, type Orientation, type Screen } from "./turned"
import { buttonKind, keyKind, touchKind, turnKind, type Input, type Reply } from "./wire"

const command = 0xe3
const shift = 0xe1
const letterV: Key = { usage: 0x19, shift: false }
const keys = { delete: 0x2a, return: 0x28 } as const
const stepMs = 16
const turnMs = 4_000
const lookMs = 50
const settleMs = 2_000
const foldTries = 3

export type Told = { readonly elements: readonly Element[] } | { readonly at: Spot }

export interface Parts {
  readonly get: (path: string) => Promise<Reply>
  readonly pasteboard: (sent: object) => Promise<Reply>
  readonly input: Input & { ready(isTouchOff: boolean): Promise<void> }
  readonly poses: Pick<Poses, "now" | "folding" | "sideways">
  readonly wait: (ms: number) => Promise<void>
  readonly now: () => number
  readonly folds: boolean
  readonly run: string
}

interface Snapshot {
  readonly screen: Shown
  readonly nodes: readonly Node[]
}

interface Node {
  readonly ref: string
  readonly role: string
  readonly label?: string
  readonly value?: string
  readonly enabled?: boolean
  readonly frame: Box
}

interface Front {
  readonly bundleId?: string
}

interface Look {
  readonly screen: Screen
  readonly reading: Reading
  readonly elements: readonly Element[]
}

const systemApp = "com.apple.springboard"

const reasonOf = ({ status, body }: Reply): { code: string; words: string } => {
  const { error, message, detail } = (
    typeof body === "object" && body !== null ? body : {}
  ) as { error?: string; message?: string; detail?: string }
  return {
    code: error ?? "",
    words: message ?? detail ?? error ?? `the simulator answered ${status}`,
  }
}

const isOk = ({ status }: Reply) => status >= 200 && status < 300

const isBroken = ({ status }: Reply) => status >= 500

const unreadable = "ax_unavailable"

export function wanted<Body>(reply: Reply): Body {
  if (isOk(reply)) return reply.body as Body
  const { code, words } = reasonOf(reply)
  const isFault = isBroken(reply) && code !== unreadable
  throw new NotDone(isFault ? "notDone" : "refused", words)
}

function elementOf(node: Node, { x, y, w, h }: Box, run: string): Element {
  const { ref, role, label, value, enabled } = node
  return {
    element: `${run}-${ref.replace(/^@/, "")}`,
    role,
    ...(label ? { label } : {}),
    ...(value ? { value } : {}),
    enabled: enabled !== false,
    x,
    y,
    width: w,
    height: h,
  }
}

export class Simulator {
  readonly #finger: Finger
  #isSettled = false
  #folds = 0
  #hinge: "off" | "starting" | "on" = "off"

  constructor(private readonly parts: Parts) {
    this.#finger = new Finger({
      ...parts,
      screen: () => this.#screen(),
      send: (touch) => parts.input.send(touchKind, touch),
    })
  }

  async answer(asked: Asked): Promise<Told | undefined> {
    if (asked.ask === "ready") return this.#ready(asked.isTouchOff)
    if (asked.ask !== "touch" && asked.ask !== "describe") await this.#finger.clear()
    switch (asked.ask) {
      case "describe":
        return this.#describe()
      case "tapElement":
        return this.#tapElement(asked.element)
      case "tapSpot":
        await this.#touch(asked.at, [asked.at], tapMs)
        return { at: asked.at }
      case "touch":
        return this.#finger.step(asked)
      case "drag":
        return this.#touch(asked.from, spotsAfter(asked), stepMs)
      case "type":
        return asked.byKeys ? this.#typeByKeys(asked.text) : this.#paste(asked.text)
      case "press":
        return this.#press(asked.button)
      case "fold":
        await this.parts.poses.folding(() => this.#fold(asked.degrees))
        return undefined
      case "turn":
        return this.#turn(asked.to)
    }
  }

  async #ready(isTouchOff: boolean): Promise<undefined> {
    const { hingeDegrees } = await this.#screen()
    await this.parts.input.ready(isTouchOff)
    if (hingeDegrees !== undefined && this.#hinge === "off") void this.#startHinge()
  }

  async #startHinge(): Promise<void> {
    this.#hinge = "starting"
    const folds = this.#folds
    for (let tries = 0; this.#hinge === "starting" && tries < foldTries; tries += 1)
      try {
        const { hingeDegrees } = await this.#screen()
        if (hingeDegrees === undefined || folds !== this.#folds) break
        await this.parts.input.fold(hingeDegrees)
        this.#hinge = "on"
      } catch {
        continue
      }
    if (this.#hinge === "starting") this.#hinge = "off"
  }

  async #fold(degrees: number): Promise<void> {
    this.#folds += 1
    for (let tries = 1; ; tries += 1)
      try {
        await this.parts.input.fold(degrees)
        this.#hinge = "on"
        return
      } catch (error) {
        const isRefused = error instanceof NotDone && error.why === "refused"
        if (!isRefused || tries === foldTries) throw error
      }
  }

  async #describe(): Promise<Told> {
    const { elements } = await this.#look()
    return { elements }
  }

  async #look(): Promise<Look> {
    const { get, poses, run } = this.parts
    const screen = await this.#screen()
    const front = await get("/foreground")
    const { screen: shown, nodes } = wanted<Snapshot>(await get("/ax/snapshot?all=1"))
    const reading = {
      shown,
      isSystem: isOk(front) && (front.body as Front).bundleId === systemApp,
      sideways: poses.sideways,
    }
    const elements = nodes.flatMap((node) => {
      const seen = seenAt(screen, reading, node.frame)
      return seen.w > 0 && seen.h > 0 ? [elementOf(node, seen, run)] : []
    })
    return { screen, reading, elements }
  }

  async #screen(): Promise<Screen> {
    const { get, wait, now, folds } = this.parts
    const read = async () => wanted<Screen>(await get("/config"))
    const began = now()
    let last: Screen | undefined
    let screen = await read()
    while (!this.#isSettled) {
      this.#isSettled = isSure(screen, last, folds) || now() - began > settleMs
      if (this.#isSettled) break
      await wait(lookMs)
      last = screen
      screen = await read()
    }
    return screen
  }

  async #tapElement(element: string): Promise<Told> {
    const run = `${this.parts.run}-`
    if (!element.startsWith(run)) throw new NotDone("gone", `${element} is gone`)
    const { screen, reading, elements } = await this.#look()
    if (appTurnOf(screen, reading) === undefined)
      throw new NotDone(
        "refused",
        "The phone was turned outside Nessa, so an item on it can't be found. Turn it upright and try again.",
      )
    const seen = elements.find((each) => each.element === element)
    if (!seen) throw new NotDone("gone", `${element} is gone`)
    const at = { x: seen.x + seen.width / 2, y: seen.y + seen.height / 2 }
    await this.#touch(at, [at], tapMs)
    return { at }
  }

  async #touch(
    first: Spot,
    others: readonly Spot[],
    between: number,
  ): Promise<undefined> {
    const screen = await this.#screen()
    const { input, wait, now } = this.parts
    const edge = others[0] === first ? undefined : edgeOf(screen, first)
    const touch = (type: string, spot: Spot) =>
      input.send(touchKind, { type, ...spot, ...(edge ? { edge } : {}) })
    let at = uprightSpot(screen, first)
    await touch("begin", at)
    const began = now()
    try {
      for (const [step, spot] of others.entries()) {
        const early = (step + 1) * between - (now() - began)
        if (early <= -between && step < others.length - 1) continue
        const next = uprightSpot(screen, spot)
        if (early > 0) await wait(early)
        if (next.x === at.x && next.y === at.y) continue
        await touch("move", next)
        at = next
      }
    } catch (error) {
      await touch("end", at).catch(() => {})
      throw halfDone(error)
    }
    await begun(() => touch("end", at))
  }

  async #turn(orientation: Orientation): Promise<undefined> {
    const { input, poses, wait, now } = this.parts
    await input.tell(turnKind, { orientation })
    const began = now()
    while (poses.now?.orientation !== orientation) {
      if (now() - began > turnMs) throw new NotDone("refused", "The phone didn’t turn")
      await wait(lookMs)
    }
  }

  async #press(button: PhoneButton): Promise<undefined> {
    const { input } = this.parts
    if (button === "home" || button === "side") {
      await input.send(buttonKind, { button: button === "side" ? "lock" : "home" })
      return
    }
    const usage = keys[button]
    await input.send(keyKind, { type: "down", usage })
    await begun(() => input.send(keyKind, { type: "up", usage }))
  }

  async #typeByKeys(text: string): Promise<undefined> {
    let isBegun = false
    const step = async (next: () => Promise<undefined>) => {
      await (isBegun ? begun(next) : next())
      isBegun = true
    }
    for (const typed of typedByKeys(text))
      if ("pasted" in typed) await step(() => this.#paste(typed.pasted))
      else for (const key of typed.keys) await step(() => this.#key(key))
  }

  async #paste(text: string): Promise<undefined> {
    wanted(await this.parts.pasteboard({ text }))
    await this.#holding(command, () => this.#key(letterV))
  }

  async #key({ usage, shift: isShifted }: Key): Promise<undefined> {
    if (isShifted) return this.#holding(shift, () => this.#key({ usage, shift: false }))
    await this.#holding(usage, () => Promise.resolve())
  }

  async #holding(usage: number, meanwhile: () => Promise<unknown>): Promise<undefined> {
    const { input } = this.parts
    await input.send(keyKind, { type: "down", usage })
    try {
      await begun(meanwhile)
    } finally {
      await begun(() => input.send(keyKind, { type: "up", usage }))
    }
  }
}

const isSure = (screen: Screen, last: Screen | undefined, folds: boolean) =>
  screen.width > 0 &&
  (!folds ||
    (screen.hingeDegrees !== undefined &&
      JSON.stringify(screen) === JSON.stringify(last)))

async function begun<Done>(step: () => Promise<Done>): Promise<Done> {
  try {
    return await step()
  } catch (error) {
    throw halfDone(error)
  }
}

export function spotsAfter({
  from,
  to,
  milliseconds,
}: {
  readonly from: Spot
  readonly to: Spot
  readonly milliseconds: number
}): readonly Spot[] {
  const steps = Math.max(1, Math.round(milliseconds / stepMs))
  return Array.from({ length: steps }, (_, step) => ({
    x: from.x + ((to.x - from.x) * (step + 1)) / steps,
    y: from.y + ((to.y - from.y) * (step + 1)) / steps,
  }))
}

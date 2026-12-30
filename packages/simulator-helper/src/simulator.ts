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
import {
  edgeOf,
  turnIsKnown,
  uprightSpot,
  type Orientation,
  type Screen,
  type Shown,
} from "./turned"
import type { Input, Reply } from "./wire"

const touchKind = 0x03
const buttonKind = 0x04
const keyKind = 0x06
const turnKind = 0x07
const command = 0xe3
const shift = 0xe1
const letterV: Key = { usage: 0x19, shift: false }
const keys = { delete: 0x2a, return: 0x28 } as const
const stepMs = 16
const turnMs = 4_000
const lookMs = 50

export type Told = { readonly elements: readonly Element[] } | { readonly at: Spot }

interface Acted {
  readonly target: { readonly center: Spot }
}

export interface Parts {
  readonly get: (path: string) => Promise<Reply>
  readonly post: (path: string, sent: object) => Promise<Reply>
  readonly pasteboard: (sent: object) => Promise<Reply>
  readonly input: Input
  readonly poses: Pick<Poses, "now" | "folding">
  readonly wait: (ms: number) => Promise<void>
  readonly now: () => number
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
  readonly frame: {
    readonly x: number
    readonly y: number
    readonly w: number
    readonly h: number
  }
}

const goneCodes: ReadonlySet<string> = new Set([
  "invalid_ref",
  "no_snapshot",
  "unknown_ref",
  "stale_ref",
  "offscreen",
])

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

function wanted<Body>(reply: Reply): Body {
  if (isOk(reply)) return reply.body as Body
  const { code, words } = reasonOf(reply)
  const isFault = isBroken(reply) && code !== unreadable
  throw new NotDone(isFault ? "notDone" : "refused", words)
}

const middleSeen = (middle: number, length: number, whole: number) =>
  (part(middle - length / 2, whole) + part(middle + length / 2, whole)) / 2

const part = (length: number, whole: number) =>
  Math.round(Math.min(1, Math.max(0, length / whole)) * 10_000) / 10_000

function elementOf(node: Node, screen: Shown, run: string): Element {
  const { ref, role, label, value, enabled, frame } = node
  const x = part(frame.x, screen.width)
  const y = part(frame.y, screen.height)
  return {
    element: `${run}-${ref.replace(/^@/, "")}`,
    role,
    ...(label ? { label } : {}),
    ...(value ? { value } : {}),
    enabled: enabled !== false,
    x,
    y,
    width: part(part(frame.x + frame.w, screen.width) - x, 1),
    height: part(part(frame.y + frame.h, screen.height) - y, 1),
  }
}

export class Simulator {
  readonly #finger: Finger

  constructor(private readonly parts: Parts) {
    this.#finger = new Finger({
      ...parts,
      screen: () => this.#screen(),
      send: (touch) => parts.input.send(touchKind, touch),
    })
  }

  async answer(asked: Asked): Promise<Told | undefined> {
    if (asked.ask !== "touch" && asked.ask !== "describe") await this.#finger.lift()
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
        await this.parts.poses.folding(() => this.parts.input.fold(asked.degrees))
        return undefined
      case "turn":
        return this.#turn(asked.to)
    }
  }

  async #describe(): Promise<Told> {
    const { screen, nodes } = await this.#shown()
    return { elements: nodes.map((node) => elementOf(node, screen, this.parts.run)) }
  }

  async #shown(): Promise<Snapshot> {
    return wanted<Snapshot>(await this.parts.get("/ax/snapshot"))
  }

  async #screen(): Promise<Screen> {
    return wanted<Screen>(await this.parts.get("/config"))
  }

  async #tapElement(element: string): Promise<Told> {
    const run = `${this.parts.run}-`
    if (!element.startsWith(run)) throw new NotDone("gone", `${element} is gone`)
    const turned = await this.#screen()
    const { screen, nodes } = await this.#shown()
    if (!turnIsKnown(turned, screen))
      throw new NotDone(
        "refused",
        "The phone was turned outside Nessa, so an item on it can't be found. Turn it upright and try again.",
      )
    const ref = element.slice(run.length)
    const reply = await begun(() => this.parts.post("/ax/act", { ref }))
    if (isOk(reply)) {
      const { x, y } = (reply.body as Acted).target.center
      const { w = 0, h = 0 } = nodes.find((node) => node.ref === `@${ref}`)?.frame ?? {}
      return {
        at: { x: middleSeen(x, w, screen.width), y: middleSeen(y, h, screen.height) },
      }
    }
    const { code, words } = reasonOf(reply)
    if (goneCodes.has(code)) throw new NotDone("gone", words)
    throw new NotDone(isBroken(reply) ? "perhapsDone" : "refused", words)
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

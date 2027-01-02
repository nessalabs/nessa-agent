import { halfDone, NotDone } from "./asked"
import { consumerPage, keyboardPage, type OwnHand, type Session } from "./own-hand"
import { buttonKind, keyKind, touchKind, type Input } from "./wire"

const powerButton = 0x30
const finger = "finger"

type Sent = { readonly type: string; readonly x: number; readonly y: number } & {
  readonly usage: number
  readonly button: string
}

const isTouchOff = (error: unknown) =>
  error instanceof NotDone && error.why === "touchOff"

export class Hands implements Input {
  #isOwn = false
  readonly #heldBy = new Map<typeof finger | number, Session | Input>()

  constructor(
    private readonly serveSim: Input,
    private readonly own: OwnHand | undefined,
  ) {}

  async ready(isTouchOff: boolean): Promise<void> {
    if (!isTouchOff) return
    if (!this.own) throw new NotDone("touchOff", "Touch is switched off on this phone")
    await this.own.ready()
    this.#isOwn = true
  }

  async send(kind: number, message: object): Promise<void> {
    const { own, serveSim } = this
    const sent = message as Sent
    const part = kind === touchKind ? finger : kind === keyKind ? sent.usage : undefined
    const isLift = sent.type === "end" || sent.type === "up"
    const heldBy = part === undefined ? undefined : this.#heldBy.get(part)
    if (part !== undefined && isLift) this.#heldBy.delete(part)
    if (!this.#isOwn || !own) {
      try {
        await serveSim.send(kind, message)
        if (part !== undefined && !isLift) this.#heldBy.set(part, serveSim)
        return
      } catch (error) {
        if (!own || !isTouchOff(error)) throw error
        await own.ready()
        this.#isOwn = true
      }
    }
    if (part === undefined) return this.#press(own, kind, sent)
    if (isLift && heldBy === undefined) return
    const session = await own.open()
    if (isLift && heldBy !== session)
      throw new NotDone("perhapsDone", "The phone let go of this before it was lifted")
    if (part === finger) return this.#touch(session, sent, heldBy === session)
    await this.#key(session, sent)
  }

  fold(degrees: number): Promise<void> {
    return this.serveSim.fold(degrees)
  }

  tell(kind: number, message: object): Promise<void> {
    return this.serveSim.tell(kind, message)
  }

  async #touch(session: Session, sent: Sent, isDown: boolean): Promise<void> {
    if (sent.type === "end") return session.up(sent)
    if (isDown && sent.type === "move") return session.move(sent)
    this.#heldBy.set(finger, session)
    await session.down(sent)
  }

  async #key(session: Session, { type, usage }: Sent): Promise<void> {
    if (type === "up") return session.key(type, keyboardPage, usage)
    for (const [held, by] of this.#heldBy) {
      if (held === finger || by === session) continue
      await session.key("down", keyboardPage, held)
      this.#heldBy.set(held, session)
    }
    await session.key(type, keyboardPage, usage)
    this.#heldBy.set(usage, session)
  }

  async #press(own: OwnHand, kind: number, sent: Sent): Promise<void> {
    if (kind !== buttonKind || sent.button !== "lock")
      return this.serveSim.send(kind, sent)
    const session = await own.open()
    await session.key("down", consumerPage, powerButton)
    try {
      await session.key("up", consumerPage, powerButton)
    } catch (error) {
      throw halfDone(error)
    }
  }
}

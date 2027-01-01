import { NotDone } from "./asked"
import { consumerPage, keyboardPage, type OwnHand } from "./own-hand"
import { buttonKind, keyKind, touchKind, type Input } from "./wire"

const powerButton = 0x30

type Sent = { readonly type: string; readonly x: number; readonly y: number } & {
  readonly usage: number
  readonly button: string
}

const isTouchOff = (error: unknown) =>
  error instanceof NotDone && error.why === "touchOff"

export class Hands implements Input {
  #isOwn = false
  #isDown = false
  readonly #keysDown = new Set<number>()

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
    const { own } = this
    const sent = message as Sent
    if (this.#isOwn && own) return this.#sendOwn(own, kind, sent)
    try {
      await this.serveSim.send(kind, message)
    } catch (error) {
      if (!own || !isTouchOff(error)) throw error
      return this.#takeOver(own, kind, sent)
    }
    if (kind === touchKind) this.#isDown = sent.type !== "end"
    if (kind !== keyKind) return
    if (sent.type === "down") this.#keysDown.add(sent.usage)
    else this.#keysDown.delete(sent.usage)
  }

  fold(degrees: number): Promise<void> {
    return this.serveSim.fold(degrees)
  }

  tell(kind: number, message: object): Promise<void> {
    return this.serveSim.tell(kind, message)
  }

  async #takeOver(own: OwnHand, kind: number, sent: Sent): Promise<void> {
    const isLift =
      kind === touchKind
        ? sent.type === "end" && this.#isDown
        : kind === keyKind && sent.type === "up" && this.#keysDown.has(sent.usage)
    await own.ready()
    this.#isOwn = true
    if (isLift)
      throw new NotDone("perhapsDone", "Touch was switched off before this was let go")
    for (const usage of this.#keysDown) await own.key("down", keyboardPage, usage)
    await this.#sendOwn(own, kind, sent)
  }

  async #sendOwn(own: OwnHand, kind: number, sent: Sent): Promise<void> {
    if (kind === touchKind) return own.touch(sent)
    if (kind === keyKind) return own.key(sent.type, keyboardPage, sent.usage)
    if (kind !== buttonKind || sent.button !== "lock")
      return this.serveSim.send(kind, sent)
    await own.key("down", consumerPage, powerButton)
    await own.key("up", consumerPage, powerButton)
  }
}

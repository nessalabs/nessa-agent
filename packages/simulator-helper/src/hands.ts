import { NotDone } from "./asked"
import { consumerPage, keyboardPage, type OwnHand } from "./own-hand"
import { buttonKind, keyKind, touchKind, type Input } from "./wire"
import type { Screen } from "./turned"

const powerButton = 0x30

type Sent = { readonly type: string; readonly x: number; readonly y: number } & {
  readonly usage: number
  readonly button: string
}

const isTouchOff = (error: unknown) =>
  error instanceof NotDone && error.why === "touchOff"

export class Hands implements Input {
  #isOwn = false

  constructor(
    private readonly serveSim: Input,
    private readonly own: OwnHand | undefined,
    private readonly screen: () => Screen | undefined,
  ) {}

  async ready(isTouchOff: boolean): Promise<void> {
    if (!isTouchOff) return
    if (!this.own) throw new NotDone("touchOff", "Touch is switched off on this phone")
    await this.own.ready()
    this.#isOwn = true
  }

  async send(kind: number, message: object): Promise<void> {
    const { own } = this
    if (this.#isOwn && own) return this.#sendOwn(own, kind, message)
    try {
      await this.serveSim.send(kind, message)
    } catch (error) {
      if (!own || !isTouchOff(error)) throw error
      await this.#sendOwn(own, kind, message)
      this.#isOwn = true
    }
  }

  fold(degrees: number): Promise<void> {
    return this.serveSim.fold(degrees)
  }

  tell(kind: number, message: object): Promise<void> {
    return this.serveSim.tell(kind, message)
  }

  async #sendOwn(own: OwnHand, kind: number, message: object): Promise<void> {
    const sent = message as Sent
    if (kind === touchKind) return own.touch(sent, this.screen())
    if (kind === keyKind) return own.key(sent.type, keyboardPage, sent.usage)
    if (kind !== buttonKind || sent.button !== "lock")
      return this.serveSim.send(kind, message)
    await own.key("down", consumerPage, powerButton)
    await own.key("up", consumerPage, powerButton)
  }
}

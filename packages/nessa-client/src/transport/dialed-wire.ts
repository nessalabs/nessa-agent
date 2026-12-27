import type { VisitorDial } from "../ports/visitor-dial.js"
import type { Wire, WireEvents } from "../ports/wire.js"

const PROVE = "visitor.prove"

type Heard = {
  readonly type?: unknown
  readonly event?: unknown
  readonly id?: unknown
  readonly ok?: unknown
  readonly payload?: { readonly nonce?: unknown }
}

function heard(raw: string): Heard {
  try {
    const frame: unknown = JSON.parse(raw)
    return typeof frame === "object" && frame !== null ? frame : {}
  } catch {
    return {}
  }
}

export class DialedWire implements Wire {
  private step: "challenge" | "proving" | "proved" = "challenge"

  constructor(
    private readonly inner: Wire,
    private readonly dial: VisitorDial,
  ) {}

  get isOpen(): boolean {
    return this.inner.isOpen
  }

  opened(signal?: AbortSignal): Promise<void> {
    return this.inner.opened(signal)
  }

  send(text: string): void {
    this.inner.send(text)
  }

  close(): void {
    this.inner.close()
  }

  listen(events: WireEvents): void {
    this.inner.listen({
      text: (raw) => {
        if (this.step === "proved") events.text(raw)
        else this.admit(heard(raw))
      },
      closed: (code, reason) => events.closed(code, reason),
    })
  }

  private admit(frame: Heard): void {
    const nonce = frame.payload?.nonce
    if (
      this.step === "challenge" &&
      frame.event === "visitor.challenge" &&
      typeof nonce === "string"
    ) {
      this.step = "proving"
      this.dial.prove(nonce).then(
        (params) => {
          if (!this.isOpen) return
          this.send(JSON.stringify({ type: "req", id: PROVE, method: PROVE, params }))
        },
        () => this.close(),
      )
      return
    }
    if (this.step === "proving" && frame.id === PROVE && frame.ok === true) {
      this.step = "proved"
      return
    }
    this.close()
  }
}

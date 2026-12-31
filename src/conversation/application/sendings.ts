import { cardOf, type SendingEnded, type SendingNow, type Text } from "../model/sending"

export type Sendings = {
  readonly of: (card: string) => SendingNow | undefined
  readonly send: (text: Text) => Promise<SendingNow>
  readonly subscribe: (listener: () => void) => () => void
}

export function createSendings(send: (text: Text) => Promise<SendingEnded>): Sendings {
  const all = new Map<string, SendingNow>()
  const listeners = new Set<() => void>()
  const set = (card: string, now: SendingNow) => {
    all.set(card, now)
    for (const listener of listeners) listener()
    return now
  }
  return {
    of: (card) => all.get(card),
    async send(text) {
      const card = cardOf(text)
      const before = all.get(card)
      if (before?.kind === "sending" || before?.kind === "sent") return before
      set(card, { kind: "sending" })
      try {
        return set(card, await send(text))
      } catch (cause) {
        console.info("A text was not answered for", cause)
        return set(card, { kind: "unknown" })
      }
    },
    subscribe(listener) {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
  }
}

import {
  cardNext,
  leaves,
  noCard,
  shownCard,
  type CardAsk,
  type CardEffect,
  type CardEvent,
  type CardLine,
  type CardShown,
  type HeldTurn,
} from "../model/card"

export type AnswerSent = "sent" | "gone" | "refused" | "unsure"

export type CardPress =
  | { readonly kind: "closed"; readonly number: number }
  | { readonly kind: "picked"; readonly number: number; readonly label: string }
  | { readonly kind: "mouse"; readonly number: number; readonly isOver: boolean }
  | { readonly kind: "stepped"; readonly number: number; readonly to: "next" | "back" }
  | { readonly kind: "guessed"; readonly number: number; readonly at: number }
  | { readonly kind: "movedOn"; readonly number: number }

export interface ScreenCardPorts {
  draw(card: CardShown | null): Promise<void>
  takesClicks(): Promise<boolean>
  letGo(turn: string): Promise<void>
  carry(from: string, to: string): Promise<{ readonly app: string } | null>
  answer(answer: {
    readonly askId: string
    readonly label: string
    readonly turn: string
    readonly screen: { readonly app: string } | null
  }): Promise<AnswerSent>
  newTurn(): string
  readonly timers: {
    now(): number
    setTimeout(run: () => void, ms: number): unknown
    clearTimeout(handle: unknown): void
  }
}

export type ScreenCard = ReturnType<typeof screenCard>

export function screenCard(ports: ScreenCardPorts) {
  const { timers } = ports
  let state = noCard
  let drawn = JSON.stringify(null)
  let timer: unknown
  let cleared = 0

  async function answer({
    askId,
    label,
    from,
  }: Extract<CardEffect, { do: "answer" }>): Promise<void> {
    const turn = ports.newTurn()
    const screen = await ports.carry(from.turn, turn)
    const sent = await ports
      .answer({ askId, label, turn, screen })
      .catch((error: unknown): AnswerSent => {
        console.warn("Ask: whether the answer was taken is not known", error)
        return "unsure"
      })
    if (sent === "refused") {
      await ports.carry(turn, from.turn)
      step({ kind: "not-sent", askId, turn: from.turn })
      return
    }
    step({ kind: "sent", askId })
    if (sent === "unsure" || sent === "gone") await ports.letGo(turn)
  }

  function step(event: CardEvent): Promise<void> {
    const next = cardNext(state, event, timers.now())
    state = next.state
    timers.clearTimeout(timer)
    const leavesAt = leaves(state)
    if (leavesAt !== null)
      timer = timers.setTimeout(
        () => void step({ kind: "time" }),
        Math.max(0, leavesAt - timers.now()),
      )
    for (const effect of next.effects)
      void (effect.do === "answer" ? answer(effect) : ports.letGo(effect.turn))
    const card = shownCard(state)
    const wanted = JSON.stringify(card)
    if (wanted === drawn) return Promise.resolve()
    drawn = wanted
    const done = ports.draw(card)
    done.catch((error: unknown) => console.warn("Ask: the card was not drawn", error))
    return done
  }

  return {
    said: (from: HeldTurn, line: CardLine) => step({ kind: "said", from, line }),
    async ended(from: HeldTurn, askId?: string): Promise<void> {
      const before = cleared
      const canAnswer =
        askId !== undefined && (await ports.takesClicks()) && cleared === before
      void step({ kind: "ended", from, ...(canAnswer ? { askId } : {}) })
    },
    asks: (asks: readonly CardAsk[]) => void step({ kind: "asks", asks }),
    pressed: (press: CardPress) => void step(press),
    newAsk() {
      cleared += 1
      void step({ kind: "new-ask" })
    },
    lost() {
      cleared += 1
      void step({ kind: "lost" })
    },
  }
}

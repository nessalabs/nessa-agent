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
  | { readonly kind: "replied"; readonly number: number; readonly text: string }
  | { readonly kind: "attended"; readonly number: number; readonly isAttended: boolean }
  | { readonly kind: "stepped"; readonly number: number; readonly to: "next" | "back" }
  | { readonly kind: "guessed"; readonly number: number; readonly at: number }
  | { readonly kind: "movedOn"; readonly number: number }

export interface CarriedPlace {
  readonly app: string
  readonly chat: string
}

export interface ScreenCardPorts {
  draw(card: CardShown | null): Promise<void>
  takesClicks(): Promise<boolean>
  letGo(turn: string): Promise<void>
  carry(from: string, to: string): Promise<CarriedPlace | null>
  answer(answer: {
    readonly askId: string
    readonly label: string
    readonly turn: string
    readonly screen: { readonly app: string } | null
  }): Promise<AnswerSent>
  reply(reply: {
    readonly chat: string
    readonly text: string
    readonly turn: string
    readonly screen: { readonly app: string }
  }): Promise<AnswerSent>
  newTurn(): string
  readonly timers: {
    now(): number
    setTimeout(run: () => void, ms: number): unknown
    clearTimeout(handle: unknown): void
  }
}

export interface TurnEnd {
  readonly askId?: string | undefined
  readonly isTaken?: boolean | undefined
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
    const place = await ports.carry(from.turn, turn)
    const screen = place && { app: place.app }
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

  async function reply({
    text,
    from,
  }: Extract<CardEffect, { do: "reply" }>): Promise<void> {
    const turn = ports.newTurn()
    const place = await ports.carry(from.turn, turn)
    if (!place) return void step({ kind: "reply-sent", turn: from.turn })
    const { app, chat } = place
    const sent = await ports
      .reply({ chat, text, turn, screen: { app } })
      .catch((error: unknown): AnswerSent => {
        console.warn("Ask: whether the reply was taken is not known", error)
        return "unsure"
      })
    if (sent === "refused") {
      await ports.carry(turn, from.turn)
      return void step({ kind: "reply-not-sent", turn: from.turn })
    }
    void step({ kind: "reply-sent", turn: from.turn })
    if (sent !== "sent") await ports.letGo(turn)
  }

  function act(effect: CardEffect): Promise<void> {
    if (effect.do === "answer") return answer(effect)
    return effect.do === "reply" ? reply(effect) : ports.letGo(effect.turn)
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
    for (const effect of next.effects) void act(effect)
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
    async ended(from: HeldTurn, { askId, isTaken = false }: TurnEnd = {}): Promise<void> {
      const before = cleared
      const takesClicks = await ports.takesClicks()
      const isAsked = askId !== undefined && takesClicks && cleared === before
      void step({
        kind: "ended",
        from,
        ...(isAsked ? { askId } : {}),
        isTaken: isTaken || !takesClicks,
      })
    },
    replying(): string | null {
      const { line } = state
      return line?.reply && line.reply.phase !== "sending" ? line.from.turn : null
    },
    spoken: (turn: string) => void step({ kind: "spoken", turn }),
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

import {
  cardNext,
  leaves,
  noCard,
  onScreen,
  shownCard,
  type CardAsk,
  type CardEffect,
  type CardEvent,
  type CardLine,
  type CardShown,
  type HeldTurn,
  type OnScreen,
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

export interface PlaceScreen {
  readonly app: string
  readonly reach: "point" | "all"
  readonly shown?: Omit<OnScreen, "near">
  readonly missed?: string[]
}

export interface CarriedPlace {
  readonly screen: PlaceScreen
  readonly chat: string
}

export type Drawn = "shown" | "moved" | "on_panel"

export interface ScreenCardPorts {
  draw(card: CardShown | null): Promise<Drawn>
  takesClicks(): Promise<boolean>
  letGo(turn: string): Promise<void>
  carry(from: string, to: string): Promise<CarriedPlace | null>
  answer(answer: {
    readonly askId: string
    readonly label: string
    readonly turn: string
    readonly screen: PlaceScreen | null
  }): Promise<AnswerSent>
  reply(reply: {
    readonly chat: string
    readonly text: string
    readonly turn: string
    readonly screen: PlaceScreen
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
  let isThere = true
  let draws = 0
  let timer: unknown
  let cleared = 0
  const sending = new Map<string, (() => void)[]>()

  async function handed(
    from: string,
    send: (turn: string, place: CarriedPlace | null) => Promise<AnswerSent>,
  ): Promise<{ readonly sent: AnswerSent; readonly isBack: boolean }> {
    const turn = ports.newTurn()
    const early: (() => void)[] = []
    sending.set(turn, early)
    const place = await ports.carry(from, turn)
    const sent = await send(turn, place).catch((error: unknown): AnswerSent => {
      console.warn("Ask: whether the words were taken is not known", error)
      return "unsure"
    })
    const isBack = sent === "refused" && (await ports.carry(turn, from)) !== null
    sending.delete(turn)
    if (sent === "sent") for (const end of early) end()
    else if (sent !== "refused") await ports.letGo(turn)
    return { sent, isBack }
  }

  async function answer({
    askId,
    label,
    from,
  }: Extract<CardEffect, { do: "answer" }>): Promise<void> {
    const { sent } = await handed(from.turn, (turn, place) =>
      ports.answer({ askId, label, turn, screen: place && place.screen }),
    )
    void step(
      sent === "refused"
        ? { kind: "not-sent", askId, turn: from.turn }
        : { kind: "sent", askId },
    )
  }

  async function reply({
    text,
    from,
  }: Extract<CardEffect, { do: "reply" }>): Promise<void> {
    const { isBack } = await handed(from.turn, async (turn, place) =>
      place
        ? ports.reply({ chat: place.chat, text, turn, screen: place.screen })
        : "gone",
    )
    void step({ kind: isBack ? "reply-not-sent" : "reply-over", turn: from.turn })
  }

  function act(effect: CardEffect): Promise<void> {
    if (effect.do === "answer") return answer(effect)
    return effect.do === "reply" ? reply(effect) : ports.letGo(effect.turn)
  }

  function step(event: CardEvent): Promise<Drawn> {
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
    if (wanted === drawn) return Promise.resolve("shown")
    drawn = wanted
    draws += 1
    const draw = draws
    const done = ports.draw(card).then((how) => {
      if (draw === draws) isThere = true
      if (card && how !== "shown") void step({ kind: "movedOn", number: card.number })
      return how
    })
    done.catch((error: unknown) => {
      if (draw === draws) isThere = false
      console.warn("Ask: the card was not drawn", error)
    })
    return done
  }

  async function finished(
    from: HeldTurn,
    { askId, isTaken = false }: TurnEnd,
    before: number,
    all: () => Promise<void>,
  ): Promise<void> {
    const [takesClicks] = await Promise.all([ports.takesClicks(), all()])
    const isAsked = askId !== undefined && takesClicks && cleared === before
    void step({
      kind: "ended",
      from,
      ...(isAsked ? { askId } : {}),
      isTaken: isTaken || !takesClicks,
    })
  }

  return {
    said: (from: HeldTurn, line: CardLine) => step({ kind: "said", from, line }),
    wrote: (from: HeldTurn, id: string, line: CardLine, isOver: boolean) =>
      step({ kind: "wrote", from, id, line, isOver }).then((how): Drawn => {
        const written = state.line?.written
        const isLost = written?.id === id && written.isMoved
        return how === "shown" && isLost && (line.at || line.marks) ? "moved" : how
      }),
    ended(
      from: HeldTurn,
      end: TurnEnd = {},
      all: () => Promise<void> = () => Promise.resolve(),
    ): Promise<void> {
      const before = cleared
      const early = sending.get(from.turn)
      if (!early) return finished(from, end, before, all)
      early.push(() => void finished(from, end, before, all))
      return Promise.resolve()
    },
    replying(): string | null {
      const { line } = state
      return line?.reply && line.reply.phase !== "sending" ? line.from.turn : null
    },
    shown: () => (isThere ? onScreen(state) : null),
    looked: (turn: string) => void step({ kind: "looked", turn }),
    clickOver: (click: number) => void step({ kind: "click-over", click }),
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

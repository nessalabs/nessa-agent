import { nextTextSize, TEXT_SIZES } from "../../sketch"
import type { HostDrawing, HostMark, HostTrips } from "../../host"

export type Point = HostMark["from"]

export interface CardChoice {
  readonly label: string
  readonly means: string
}

export interface CardReply {
  readonly isTried: boolean
  readonly phase: "waiting" | "open" | "sending"
  readonly isFailed: boolean
  readonly longest: number
}

export interface CardClick {
  readonly kind: "click"
  readonly app: string
  readonly name: string
  readonly reason: string
  readonly count: {
    readonly seconds: number | null
    readonly keys: "soon" | "taken" | "none"
  }
}

export type CardFace =
  | CardClick
  | {
      readonly kind: "line"
      readonly text: string
      readonly copy: string | null
      readonly choices: readonly CardChoice[]
      readonly picked: string | null
      readonly isWriting: boolean
      readonly drawing: HostDrawing | null
      readonly trips: HostTrips | null
      readonly step: number
      readonly guess: number | null
      readonly reply: CardReply | null
    }
  | {
      readonly kind: "question"
      readonly question: string
      readonly choices: readonly CardChoice[]
      readonly picked: string | null
      readonly isFailed: boolean
    }

export type PageMark = HostMark

export interface Size {
  readonly width: number
  readonly height: number
}

export interface Sizes {
  readonly card: Size
  readonly labels: readonly (Size | null)[]
}

export interface PutMark {
  readonly from: Point
  readonly to: Point
  readonly label: Point | null
  readonly isLabelTurned: boolean
}

export interface PageCard {
  readonly number: number
  readonly at: Point | null
  readonly marks: readonly PageMark[]
  readonly textSize: number
  readonly face: CardFace
}

export interface CardPlace {
  readonly corner: Point
  readonly tip: Point | null
  readonly mouse: Point | null
  readonly marks: readonly PutMark[]
  readonly isLeft: boolean
  readonly isAbove: boolean
  readonly isTipLeft: boolean
  readonly isTipAbove: boolean
}

export interface CardPageHost {
  now(): Promise<PageCard | null>
  sized(number: number, sizes: Sizes): Promise<CardPlace | null>
  close(number: number): Promise<void>
  pick(number: number, label: string): Promise<void>
  copy(number: number): Promise<void>
  step(number: number, to: "next" | "back"): Promise<void>
  guess(number: number, at: number): Promise<void>
  click(number: number, isYes: boolean): Promise<void>
  takeKeys(number: number): Promise<boolean>
  reply(number: number, words: string): Promise<void>
  holdKeys(): Promise<string | null>
  resizeText(size: number): Promise<void>
}

export interface CardPageShown {
  readonly card: PageCard | null
  readonly place: CardPlace | null
  readonly mouse: Point | null
  readonly isLeaving: boolean
  readonly copied: "no" | "yes" | "failed"
  readonly holdKeys: string
}

const nothing: CardPageShown = {
  card: null,
  place: null,
  mouse: null,
  isLeaving: false,
  copied: "no",
  holdKeys: "",
}

const SIGNS: Readonly<Record<string, string>> = {
  control: "⌃",
  option: "⌥",
  shift: "⇧",
  command: "⌘",
}

const signsOf = (keys: string | null): string =>
  (keys ?? "")
    .split("-")
    .map((key) => (Object.hasOwn(SIGNS, key) ? SIGNS[key] : ""))
    .join("")

export type CardPage = ReturnType<typeof cardPage>

export function cardPage(host: CardPageHost) {
  const listeners = new Set<() => void>()
  let shown = nothing
  let hasHeard = false
  let asked: { readonly size: number } | null = null
  let saved = Promise.resolve()

  const set = (next: Partial<CardPageShown>) => {
    shown = { ...shown, ...next }
    for (const listener of listeners) listener()
  }
  const wrong = (what: string) => (error: unknown) =>
    console.warn(`The card could not ${what}`, error)
  const isStill = (number: number) => shown.card?.number === number && !shown.isLeaving

  function draw(card: PageCard | null): void {
    if (!card || !isStill(card.number)) asked = null
    if (!card) {
      if (shown.card) set({ isLeaving: true, mouse: null })
      return
    }
    const isSame = isStill(card.number)
    set(isSame ? { card } : { ...nothing, card })
    const { number, face } = card
    if (isSame || face.kind !== "line" || !face.reply) return
    void host
      .holdKeys()
      .then((keys) => isStill(number) && set({ holdKeys: signsOf(keys) }))
      .catch(wrong("read the keys to hold"))
  }

  return {
    snapshot: () => shown,
    subscribe(listener: () => void): () => void {
      listeners.add(listener)
      return () => void listeners.delete(listener)
    },
    draw(card: PageCard | null): void {
      hasHeard = true
      draw(card)
    },
    start(): void {
      void host
        .now()
        .then((card) => {
          if (!hasHeard) draw(card)
        })
        .catch(wrong("be read"))
    },
    mouse(at: Point | null): void {
      if (shown.card && !shown.isLeaving) set({ mouse: at })
    },
    measured(number: number, sizes: Sizes): void {
      if (!isStill(number)) return
      void host
        .sized(number, sizes)
        .then((place) => {
          if (place && isStill(number)) set({ place })
        })
        .catch(wrong("be placed"))
    },
    close: (number: number) => void host.close(number).catch(wrong("be closed")),
    pick: (number: number, label: string) =>
      void host.pick(number, label).catch(wrong("take the choice")),
    step: (number: number, to: "next" | "back") =>
      void host.step(number, to).catch(wrong("change its step")),
    guess: (number: number, at: number) =>
      void host.guess(number, at).catch(wrong("take the guess")),
    click: (number: number, isYes: boolean) =>
      void host.click(number, isYes).catch(wrong("take the answer to a click")),
    takeKeys: (number: number): Promise<boolean> =>
      host.takeKeys(number).catch((error: unknown) => {
        wrong("take the keyboard")(error)
        return false
      }),
    reply: (number: number, words: string) =>
      void host.reply(number, words).catch(wrong("take the reply")),
    resizeText(isAtMost: boolean): void {
      if (!shown.card || shown.isLeaving) return
      const from = asked?.size ?? shown.card.textSize
      const { size } = isAtMost ? TEXT_SIZES[0] : nextTextSize(from)
      const mine = { size }
      asked = mine
      saved = saved
        .then(() => host.resizeText(size))
        .catch(wrong("change the size of its text"))
        .then(() => {
          if (asked === mine) asked = null
        })
    },
    copy(number: number): void {
      void host
        .copy(number)
        .then(() => isStill(number) && set({ copied: "yes" }))
        .catch((error: unknown) => {
          wrong("copy its words")(error)
          if (isStill(number)) set({ copied: "failed" })
        })
    },
  }
}

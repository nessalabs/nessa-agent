import type {
  ScreenAction,
  ScreenAsk,
  ScreenClicked,
  ScreenClickKind,
  ScreenEnded,
  ScreenPicture,
  WindowAnswerScreenParams,
  WindowAnswerScreenResult,
} from "@nessa/client/internal"

import type {
  CarriedPlace,
  Drawn,
  PlaceScreen,
  ScreenCard,
} from "../application/screen-card"
import type { CardLine, Spot } from "../model/card"
import type { TextChange, Written } from "../../sketch"
import type { WrittenBlock } from "./card-writing"

type Answered = Omit<WindowAnswerScreenParams, "requestId">
type Answer = Omit<Answered, "commandId">

interface ClickAsk {
  readonly near: Spot
  readonly at: Spot
  readonly name: string
  readonly kind: ScreenClickKind
}

export type ClickEnd =
  | {
      readonly outcome: "clicked" | "unsure"
      readonly by: NonNullable<ScreenClicked["by"]>
    }
  | {
      readonly outcome: "refused"
      readonly code: NonNullable<WindowAnswerScreenParams["code"]>
    }

export type ClickAnswer = (
  ClickEnd | { readonly outcome: "waits"; readonly click: number }
) & {
  readonly found: { readonly name: string; readonly kind: ScreenClickKind } | null
}

function clickTold(end: ClickEnd, found: ClickAnswer["found"]): Answer {
  if (end.outcome === "refused")
    return { ...end, ...(found ? { click: { ...found } } : {}) }
  const { outcome, by } = end
  return { outcome, ...(found ? { click: { ...found, by } } : {}) }
}

export interface ScreenHost {
  begin(ask: number, turn: string): Promise<void>
  open(turn: string): Promise<{ readonly app: string; readonly near: Spot } | null>
  look(turn: string, near: Spot): Promise<Blob>
  isOneScreen(one: Spot, other: Spot): Promise<boolean>
  safe(turn: string, near: Spot): Promise<ScreenPicture["safe"] | null>
  carry(from: string, to: string): Promise<void>
  over(turn: string): Promise<void>
  read(turn: string): Promise<Answer>
  type(
    turn: string,
    words: { text: string; reading: number; replace?: string },
  ): Promise<Answer>
  click(turn: string, ask: ClickAsk): Promise<ClickAnswer>
  clickEnded(click: number): Promise<ClickEnd>
  resizeText(change: TextChange): Promise<void>
}

export interface ScreenClient {
  readonly window: { answerScreen(params: Answered): Promise<WindowAnswerScreenResult> }
  on(event: "window.screenAsked", handler: (ask: ScreenAsk) => void): () => void
  on(event: "window.screenEnded", handler: (ended: ScreenEnded) => void): () => void
}

export interface ScreenSession {
  get(): ScreenClient | null
  subscribe(listener: () => void): () => void
}

interface Asked {
  readonly app: string
  readonly near: Spot
  readonly chat: string
}

interface Held extends Asked {
  readonly shown?: PlaceScreen["shown"] | undefined
  readonly missed?: string[] | undefined
  readonly reach: PlaceScreen["reach"]
  readonly hasPicture: Promise<boolean>
  readonly isTaken?: boolean
  readonly cameFrom?: string
}

interface Missed {
  readonly turn: string
  readonly blocks: Map<
    string,
    {
      readonly isPictured: boolean
      readonly textSize: TextChange | undefined
      readonly lines: readonly string[]
    }
  >
  readonly told: Set<string>
}

export type KeepPicture = (chat: string, picture: Blob) => Promise<ScreenPicture>

function notPictured(error: unknown): Answer {
  console.warn("Ask: no picture of the screen", error)
  if (error === "over") return { outcome: "refused", code: "over" }
  return {
    outcome: "refused",
    code: error === "not-allowed" ? "not_allowed" : "not_pictured",
  }
}

const offered = ({
  app,
  reach,
  shown,
  missed,
}: Omit<Held, "hasPicture">): PlaceScreen => ({
  app,
  reach,
  ...(shown ? { shown } : {}),
  ...(missed?.length ? { missed } : {}),
})

const MOST_MISSED = 5
const LONGEST_MISSED = 120
const WHY = {
  look_first:
    "Nothing was drawn or pointed at: there was no picture yet. Call look_at_screen first.",
  moved: "Nothing was drawn or pointed at: something else is at those spots now.",
  same_size: "The size of the words on their cards stayed as it was.",
  on_panel: "Nothing was drawn or pointed at: it would lie on Nessa's own panel.",
}

function lineOf(written: Written, hasPicture: boolean): CardLine {
  const { say, point, strokes, choices, sign } = written
  return {
    text: say,
    ...(point && hasPicture ? { at: point } : {}),
    ...(strokes.length && hasPicture ? { marks: strokes } : {}),
    ...(choices.length ? { choices } : {}),
    ...(sign?.rows.length ? { trips: sign } : {}),
  }
}

export type AskedPlace = ReturnType<typeof askedPlace>

export function askedPlace(
  session: ScreenSession,
  host: ScreenHost,
  card: Pick<
    ScreenCard,
    "said" | "wrote" | "ended" | "lost" | "clickOver" | "shown" | "looked"
  >,
  keepPicture: KeepPicture,
  caughtUp: (turn: string) => Promise<void> = () => Promise.resolve(),
) {
  const turns = new Map<string, Held>()
  const missed = new Map<string, Missed>()
  let writing: Promise<void> = Promise.resolve()
  let unfollow = () => {}

  async function over(turn: string): Promise<void> {
    if (!turns.delete(turn)) return
    await host
      .over(turn)
      .catch((error: unknown) => console.warn("Ask: a turn was not ended", error))
  }

  async function clicked(
    turn: string,
    { app, near }: Held,
    { at, name, reason, clickKind: kind }: ScreenAction,
  ): Promise<Answer> {
    if (!at || !name || !reason || !kind)
      return { outcome: "refused", code: "nothing_there" }
    const { found, ...first } = await host.click(turn, { near, at, name, kind })
    if (first.outcome !== "waits") return clickTold(first, found)
    const { click } = first
    const ended = host.clickEnded(click)
    if (found)
      card
        .said(
          { turn, near },
          {
            text: reason,
            at,
            click: { click, app, name: found.name, counts: found.kind === "unsure" },
          },
        )
        .catch(() => {})
    return ended.then((end) => clickTold(end, found)).finally(() => card.clickOver(click))
  }

  function told(turn: string, receipt: Promise<WindowAnswerScreenResult>): void {
    const held = turns.get(turn)
    if (!held) return
    const hasPicture = receipt.then(
      ({ settled }) => settled || held.hasPicture,
      () => held.hasPicture,
    )
    turns.set(turn, { ...held, hasPicture })
  }

  function shownHere(): PlaceScreen["shown"] {
    const shown = card.shown()
    if (!shown) return undefined
    const { near: _, ...rest } = shown
    return rest
  }

  async function shownBy(near: Spot): Promise<PlaceScreen["shown"]> {
    const from = card.shown()?.near
    const shown = shownHere()
    if (!from || !shown || !(shown.at || shown.marks)) return shown
    const isHere = await host.isOneScreen(from, near).catch((error: unknown) => {
      console.warn("Ask: which screen the card is on is not known", error)
      return false
    })
    if (isHere) return shown
    const { at: _, marks: __, ...rest } = shown
    return rest
  }

  async function looked(turn: string, held: Held): Promise<Answer> {
    const { near, chat } = held
    turns.set(turn, { ...held, hasPicture: Promise.resolve(false) })
    card.looked(turn)
    const seen = await host.look(turn, near)
    const safe = await host.safe(turn, near).catch((error: unknown) => {
      console.warn("Ask: the part that is free of the panel is not known", error)
      return null
    })
    if (!turns.has(turn)) return { outcome: "refused", code: "over" }
    return {
      outcome: "looked",
      picture: { ...(await keepPicture(chat, seen)), ...(safe ? { safe } : {}) },
    }
  }

  async function answered(turn: string, action: ScreenAction): Promise<Answer> {
    const { kind, text, reading, replace, at, copy, marks, drawing, trips, reply } =
      action
    const held = turns.get(turn)
    if (!held) return { outcome: "refused", code: "over" }
    if (kind === "look") return looked(turn, held).catch(notPictured)
    if (kind === "show") {
      if (text === undefined) return { outcome: "unsure" }
      if ((at || marks?.length) && !(await held.hasPicture))
        return { outcome: "refused", code: "look_first" }
      if (!turns.has(turn)) return { outcome: "refused", code: "over" }
      const line = {
        text,
        ...(at ? { at } : {}),
        ...(copy ? { copy } : {}),
        ...(marks?.length ? { marks } : {}),
        ...(drawing ? { drawing } : {}),
        ...(trips ? { trips } : {}),
        ...(reply ? { reply } : {}),
      }
      return card.said({ turn, near: held.near }, line).then(
        (drawn) =>
          drawn === "shown" ? { outcome: drawn } : { outcome: "refused", code: drawn },
        () => ({ outcome: "unsure" }),
      )
    }
    if (kind === "click")
      return clicked(turn, held, action).catch((error: unknown) => {
        console.warn("Ask: whether it was clicked is not known", error)
        return { outcome: "unsure" }
      })
    if (kind === "read")
      return host.read(turn).catch((error: unknown) => {
        console.warn("Ask: the field could not be read", error)
        return { outcome: "refused", code: "app_silent" }
      })
    if (text === undefined || reading === undefined)
      return { outcome: "refused", code: "read_first" }
    const words = { text, reading, ...(replace === undefined ? {} : { replace }) }
    return host.type(turn, words).catch((error: unknown) => {
      console.warn("Ask: whether the words were typed is not known", error)
      return { outcome: "unsure" }
    })
  }

  function missedIn(chat: string): string[] {
    const { blocks, told } = missed.get(chat) ?? {}
    const lines = [...(blocks?.values() ?? [])]
      .flatMap((block) => block.lines)
      .map((line) => [...line].slice(0, LONGEST_MISSED).join(""))
      .filter((line) => !told?.has(line))
    for (const line of lines) told?.add(line)
    return [...new Set(lines)].slice(0, MOST_MISSED)
  }

  async function wrote(turn: string, block: WrittenBlock): Promise<void> {
    const held = turns.get(turn)
    if (!held || held.isTaken) return
    const { id, written, isOver } = block
    const { near, chat } = held
    const last = missed.get(chat)
    const so: Missed =
      last?.turn === turn ? last : { turn, blocks: new Map(), told: new Set() }
    const before = so.blocks.get(id)
    const { textSize } = written
    const isResizing = textSize !== undefined && textSize !== before?.textSize
    const kept = [WHY.moved, WHY.on_panel, ...(isResizing ? [] : [WHY.same_size])]
    const whys = (before?.lines ?? []).filter((each) => kept.includes(each))
    missed.set(chat, so)
    if (isResizing) {
      const isPictured = before?.isPictured === true
      const lines = before?.lines ?? []
      so.blocks.set(id, { isPictured, textSize, lines })
      await host.resizeText(textSize).catch((error: unknown) => {
        console.warn("Ask: the size of a card's text was not changed", error)
        whys.push(WHY.same_size)
        so.blocks.set(id, { isPictured, textSize, lines: [...lines, WHY.same_size] })
      })
    }
    const isPointing = written.point !== undefined || written.strokes.length > 0
    const isPictured =
      before?.isPictured === true || (isPointing && (await held.hasPicture))
    const hasPicture = !isPointing || isPictured
    const line = lineOf(written, hasPicture)
    const isEmpty = !line.text && !line.at && !line.marks && !line.choices && !line.trips
    const now = turns.get(turn)
    if (!now || now.isTaken) return
    const how: Drawn = isEmpty
      ? "shown"
      : await card.wrote({ turn, near }, id, line, isOver)
    const why = !hasPicture ? WHY.look_first : how === "shown" ? null : WHY[how]
    if (why && !whys.includes(why)) whys.push(why)
    so.blocks.set(id, { isPictured, textSize, lines: [...whys, ...written.skipped] })
  }

  function follow(): void {
    unfollow()
    for (const turn of [...turns.keys()]) void over(turn)
    card.lost()
    const client = session.get()
    if (!client) {
      unfollow = () => {}
      return
    }
    const asked = client.on("window.screenAsked", ({ commandId, turnId, action }) => {
      void answered(turnId, action)
        .then((answer) => {
          const receipt = client.window.answerScreen({ commandId, ...answer })
          if (answer.outcome === "looked") told(turnId, receipt)
          return receipt
        })
        .catch((error: unknown) =>
          console.warn("Ask: the agent was not told about the field", error),
        )
    })
    const ended = client.on("window.screenEnded", ({ turnId: turn, askId, isTaken }) => {
      const held = turns.get(turn)
      if (!held) return
      const from = { turn, near: held.near }
      if (isTaken) {
        turns.set(turn, { ...held, isTaken })
        void card.ended(from, { askId, isTaken })
      } else void card.ended(from, { askId }, () => caughtUp(turn).then(() => writing))
    })
    unfollow = () => {
      asked()
      ended()
    }
  }

  follow()
  const unsubscribe = session.subscribe(follow)
  return {
    shownBy,
    turns: () => [...turns].flatMap(([turn, { isTaken }]) => (isTaken ? [] : [turn])),
    wrote(turn: string, block: WrittenBlock): void {
      writing = writing
        .then(() => wrote(turn, block))
        .catch((error: unknown) => console.warn("Ask: a line was not drawn", error))
    },
    async open(turn: string, chat: string): Promise<PlaceScreen | null> {
      const held = turns.get(turn)
      if (held) return offered(held)
      const opened = await host.open(turn)
      if (!opened) return null
      const { app, near } = opened
      const hasPicture = Promise.resolve(false)
      const reach = "point" as const
      const place = { app, near, chat, reach, hasPicture, missed: missedIn(chat) }
      turns.set(turn, place)
      const shown = await shownBy(near)
      if (!turns.has(turn)) return null
      turns.set(turn, { ...place, shown })
      return offered({ ...place, shown })
    },
    async begin(
      ask: number,
      turn: string,
      { isPictured, ...asked }: Asked & { readonly isPictured: boolean },
    ): Promise<Pick<PlaceScreen, "missed">> {
      turns.set(turn, { ...asked, reach: "all", hasPicture: Promise.resolve(isPictured) })
      const missed = missedIn(asked.chat)
      await host.begin(ask, turn).catch((error: unknown) => {
        console.warn("Ask: the field of an ask could not be kept", error)
      })
      return missed.length ? { missed } : {}
    },
    async carry(from: string, to: string): Promise<CarriedPlace | null> {
      const held = turns.get(from)
      if (!held) return null
      if (held.cameFrom === to)
        for (const line of held.missed ?? []) missed.get(held.chat)?.told.delete(line)
      const carried = {
        ...held,
        shown: shownHere(),
        missed: held.cameFrom === to ? [] : missedIn(held.chat),
        cameFrom: held.cameFrom === to ? undefined : from,
      }
      turns.delete(from)
      turns.set(to, carried)
      await host.carry(from, to).catch((error: unknown) => {
        console.warn("Ask: a turn did not get the field", error)
      })
      if (!turns.has(to)) return null
      return { screen: offered(carried), chat: held.chat }
    },
    over,
    stop() {
      unsubscribe()
      unfollow()
    },
  }
}

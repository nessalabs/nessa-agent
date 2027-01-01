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

import type { CarriedPlace, PlaceScreen, ScreenCard } from "../application/screen-card"
import type { Spot } from "../model/card"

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
  readonly reach: PlaceScreen["reach"]
  readonly hasPicture: Promise<boolean>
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

const offered = ({ app, reach, shown }: Omit<Held, "hasPicture">): PlaceScreen => ({
  app,
  reach,
  ...(shown ? { shown } : {}),
})

export type AskedPlace = ReturnType<typeof askedPlace>

export function askedPlace(
  session: ScreenSession,
  host: ScreenHost,
  card: Pick<ScreenCard, "said" | "ended" | "lost" | "clickOver" | "shown" | "looked">,
  keepPicture: KeepPicture,
) {
  const turns = new Map<string, Held>()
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
      if (held) void card.ended({ turn, near: held.near }, { askId, isTaken })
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
    async open(turn: string, chat: string): Promise<PlaceScreen | null> {
      const held = turns.get(turn)
      if (held) return offered(held)
      const opened = await host.open(turn)
      if (!opened) return null
      const { app, near } = opened
      const hasPicture = Promise.resolve(false)
      const place = { app, near, chat, reach: "point", hasPicture } as const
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
    ): Promise<void> {
      turns.set(turn, { ...asked, reach: "all", hasPicture: Promise.resolve(isPictured) })
      await host.begin(ask, turn).catch((error: unknown) => {
        console.warn("Ask: the field of an ask could not be kept", error)
      })
    },
    async carry(from: string, to: string): Promise<CarriedPlace | null> {
      const held = turns.get(from)
      if (!held) return null
      const carried = { ...held, shown: shownHere() }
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

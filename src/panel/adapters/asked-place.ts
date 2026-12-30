import type {
  ScreenAction,
  ScreenAsk,
  ScreenClicked,
  ScreenClickKind,
  ScreenEnded,
  WindowAnswerScreenParams,
} from "@nessa/client/internal"

import type { CarriedPlace, ScreenCard } from "../application/screen-card"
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
  readonly window: { answerScreen(params: Answered): Promise<unknown> }
  on(event: "window.screenAsked", handler: (ask: ScreenAsk) => void): () => void
  on(event: "window.screenEnded", handler: (ended: ScreenEnded) => void): () => void
}

export interface ScreenSession {
  get(): ScreenClient | null
  subscribe(listener: () => void): () => void
}

interface Held {
  readonly app: string
  readonly near: Spot
  readonly chat: string
}

export type AskedPlace = ReturnType<typeof askedPlace>

export function askedPlace(
  session: ScreenSession,
  host: ScreenHost,
  card: Pick<ScreenCard, "said" | "ended" | "lost" | "clickOver">,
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

  async function answered(turn: string, action: ScreenAction): Promise<Answer> {
    const { kind, text, reading, replace, at, copy, marks, drawing, trips, reply } =
      action
    const held = turns.get(turn)
    if (!held) return { outcome: "refused", code: "over" }
    if (kind === "show") {
      if (text === undefined) return { outcome: "unsure" }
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
        () => ({ outcome: "shown" }),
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
        .then((answer) => client.window.answerScreen({ commandId, ...answer }))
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
    async begin(ask: number, turn: string, held: Held): Promise<void> {
      turns.set(turn, held)
      await host.begin(ask, turn).catch((error: unknown) => {
        console.warn("Ask: the field of an ask could not be kept", error)
      })
    },
    async carry(from: string, to: string): Promise<CarriedPlace | null> {
      const held = turns.get(from)
      if (!held) return null
      turns.delete(from)
      turns.set(to, held)
      await host.carry(from, to).catch((error: unknown) => {
        console.warn("Ask: a turn did not get the field", error)
      })
      return turns.get(to) === held ? { app: held.app, chat: held.chat } : null
    },
    over,
    stop() {
      unsubscribe()
      unfollow()
    },
  }
}

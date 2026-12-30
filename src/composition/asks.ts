import { monotonicElapsed } from "../clock"
import {
  askNotSent,
  askPanelOpen,
  askPicture,
  askTaken,
  cardTakesClicks,
  drawCard,
  nextAsk,
  onAsked,
  onCardTold,
  screenBegin,
  screenCarry,
  screenOver,
  screenClick,
  screenClickEnded,
  screenRead,
  screenType,
} from "../host"
import { askChat } from "../panel/adapters/ask-chat"
import { askedPlace, type AskedPlace } from "../panel/adapters/asked-place"
import { cardAsks } from "../panel/adapters/card-asks"
import { cardReplies } from "../panel/adapters/card-replies"
import { screenCard } from "../panel/application/screen-card"
import { LONGEST_REPLY, type CardShown } from "../panel/model/card"
import { sendAsks, type AskSource } from "../panel/application/send-asks"
import type { AppStore } from "../store"
import type { AppDependencies } from "./dependencies"

const timers = {
  now: monotonicElapsed(),
  setTimeout: (run: () => void, ms: number) => window.setTimeout(run, ms),
  clearTimeout: (handle: unknown) => window.clearTimeout(handle as number),
}

const source: AskSource = {
  next: nextAsk,
  picture: async (id) => {
    try {
      const bytes = await askPicture(id)
      return new File([bytes], "Screenshot.jpg", { type: "image/jpeg" })
    } catch (error) {
      console.warn("Ask: sent without a picture of the screen", error)
      return null
    }
  },
  taken: askTaken,
  notSent: askNotSent,
}

function drawn(card: CardShown): Parameters<typeof drawCard>[0] {
  const { number, turn, near, at = null } = card
  if (card.kind === "line")
    return {
      number,
      turn,
      near,
      at,
      marks: (card.marks ?? []).map(({ label = null, ...mark }) => ({ ...mark, label })),
      face: {
        kind: "line",
        text: card.text,
        copy: card.copy ?? null,
        drawing: card.drawing ?? null,
        trips: card.trips ?? null,
        step: card.step,
        guess: card.guess ?? null,
        reply: card.reply ? { ...card.reply, longest: LONGEST_REPLY } : null,
      },
    }
  if (card.kind === "click") {
    const { kind, click, app, name, counts, reason } = card
    const face = { kind, click, app, name, counts, reason }
    return { number, turn, near, at, marks: [], face }
  }
  const { ask, picked = null, isFailed } = card
  const { question, choices } = ask
  return {
    number,
    turn,
    near,
    at,
    marks: [],
    face: { kind: "question", question, choices, picked, isFailed },
  }
}

export function startAsks(
  store: AppStore,
  {
    attachments,
    digest,
    session,
  }: Pick<AppDependencies, "attachments" | "digest" | "session">,
): void {
  let takesClicks: Promise<boolean> | null = null
  const waiting = cardAsks(store)
  const replies = cardReplies(store)
  const card = screenCard({
    draw: (shown) => drawCard(shown && drawn(shown)),
    takesClicks: () =>
      (takesClicks ??= cardTakesClicks().catch((error: unknown) => {
        console.warn("Ask: questions stay in the panel", error)
        return false
      })),
    letGo: (turn) => place.over(turn),
    carry: (from, to) => place.carry(from, to),
    answer: waiting.answer,
    reply: replies.send,
    newTurn: () => crypto.randomUUID(),
    timers,
  })
  const place: AskedPlace = askedPlace(
    session,
    {
      begin: screenBegin,
      carry: screenCarry,
      over: screenOver,
      read: screenRead,
      type: screenType,
      click: screenClick,
      clickEnded: screenClickEnded,
    },
    card,
  )
  const chat = askChat({
    store,
    resources: attachments,
    digest,
    place,
    isPanelOpen: () =>
      askPanelOpen().catch((error: unknown) => {
        console.warn("Ask: whether the panel is open could not be read", error)
        return true
      }),
    storage: window.localStorage,
    timers,
  })
  const asked = sendAsks(source, (ask, picture, handedOver) => {
    card.newAsk()
    return chat(ask, picture, handedOver)
  })
  waiting.follow(card.asks)
  replies.follow(card)
  void onCardTold(card.pressed).catch((error: unknown) =>
    console.warn("Ask: presses on the card are not heard", error),
  )
  void onAsked(asked)
    .then(asked)
    .catch((error: unknown) => console.warn("Ask: Nessa Panel does not hear asks", error))
}

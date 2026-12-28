import type { ChatPlace } from "./chat-place"

export type HandoverStage =
  "asked" | "theirs" | "returning" | "arriving" | "here" | "over"

export type HandoverWish = "cancel" | "take_back" | "hand_back"

export interface Handover {
  readonly sessionId: string
  readonly side: "given" | "received"
  readonly stage: HandoverStage
  readonly username: string
  readonly trouble: string | null
  readonly told: string | null
}

export interface HandoverAsk {
  readonly invitationId: string
  readonly username: string
  readonly title: string | null
  readonly bytes: number
  readonly askedAtMs: number
}

export interface HandoverAsks {
  readonly isSignedIn: boolean
  readonly items: readonly HandoverAsk[]
  readonly trouble: string | null
}

export const signedOut: HandoverAsks = { isSignedIn: false, items: [], trouble: null }

export function handoverOf(
  handovers: Readonly<Record<string, Handover>>,
  sessionId: string,
): Handover | undefined {
  return Object.hasOwn(handovers, sessionId) ? handovers[sessionId] : undefined
}

export function takesMessages(handover: Pick<Handover, "stage"> | undefined): boolean {
  return handover === undefined || handover.stage === "here"
}

export function mayHandOff(chat: {
  readonly isSignedIn: boolean
  readonly isOwnHere: boolean
  readonly isInProject: boolean
  readonly isMoving: boolean
  readonly place: Pick<ChatPlace, "work"> | undefined
  readonly handover: Handover | undefined
}): boolean {
  return (
    chat.isSignedIn &&
    chat.isOwnHere &&
    chat.isInProject &&
    !chat.isMoving &&
    (chat.place === undefined || chat.place.work === "here") &&
    chat.handover === undefined
  )
}

export function wishFor({
  side,
  stage,
  told,
}: Pick<Handover, "side" | "stage" | "told">): HandoverWish | null {
  switch (stage) {
    case "asked":
      return "cancel"
    case "theirs":
      return "take_back"
    case "here":
      return "hand_back"
    case "returning":
      return side === "given" && told !== null ? "take_back" : null
    case "arriving":
    case "over":
      return null
  }
}

export function standing({ side, stage, username, told }: Handover): string {
  switch (stage) {
    case "asked":
      return `Waiting for ${username}`
    case "theirs":
      return `Handed off to ${username}`
    case "returning":
      if (side === "received") return `Going back to ${username}…`
      return told === null ? "Coming back…" : "Didn’t come back"
    case "arriving":
      return "Opening…"
    case "here":
      return `From ${username}`
    case "over":
      return told === null ? `Handed back to ${username}` : toldAs(told, username)
  }
}

export function isWishDone(wish: HandoverWish, now: Handover | undefined): boolean {
  if (!now) return wish !== "hand_back"
  if (wish === "hand_back") return now.stage === "returning" || now.stage === "over"
  return now.stage === "returning" && now.told === null
}

export function toldAs(why: string, username: string): string {
  const isName =
    username !== "" &&
    why.startsWith(username) &&
    !/^[a-z0-9-]/u.test(why.slice(username.length))
  const opened = isName ? why : why.charAt(0).toUpperCase() + why.slice(1)
  return /[.!?…]$/u.test(opened) ? opened : `${opened}.`
}

export function noteOn(
  { stage, username, trouble, told }: Handover,
  said: string | undefined,
): string | undefined {
  const why = said ?? trouble ?? (stage === "over" ? null : told)
  return why === null ? undefined : toldAs(why, username)
}

export interface Handoffs {
  readonly asks: readonly HandoverAsk[]
  readonly arriving: readonly Handover[]
  readonly given: readonly Handover[]
}

export function handoffsIn(
  asks: HandoverAsks,
  handovers: Readonly<Record<string, Handover>>,
  isThere: (handover: Handover) => boolean,
): Handoffs {
  const there = Object.values(handovers).filter(isThere)
  return {
    asks: asks.items,
    given: there.filter(({ side }) => side === "given"),
    arriving: there.filter(({ stage }) => stage === "arriving"),
  }
}

export function openedOrShut(
  before: Readonly<Record<string, Handover>>,
  after: readonly Handover[],
): boolean {
  const now = new Map(after.map((each) => [each.sessionId, each]))
  const isNew = ({ sessionId, stage }: Handover) =>
    stage === "here" && handoverOf(before, sessionId) === undefined
  return (
    after.some(isNew) ||
    Object.values(before).some(
      (each) => takesMessages(each) !== takesMessages(now.get(each.sessionId)),
    )
  )
}

export function wishText(wish: HandoverWish, username: string): string {
  switch (wish) {
    case "cancel":
      return "Cancel handoff"
    case "take_back":
      return `Take back from ${username}…`
    case "hand_back":
      return `Hand back to ${username}`
  }
}

export function isHandedTo(username: string, now: Handover | undefined): boolean {
  return now?.side === "given" && now.username === usernameTyped(username).toLowerCase()
}

export function usernameTyped(text: string): string {
  return text.trim().replace(/^@/u, "")
}

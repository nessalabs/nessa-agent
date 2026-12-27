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
      return side === "given" ? "Coming back…" : `Going back to ${username}…`
    case "arriving":
      return "Opening…"
    case "here":
      return `From ${username}`
    case "over":
      return told === null ? `Handed back to ${username}` : toldAs(told, username)
  }
}

export function toldAs(why: string, username: string): string {
  const isName = why.startsWith(username)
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

export interface Sent {
  readonly given: readonly Handover[]
  readonly arriving: readonly Handover[]
}

export function handedAround(handovers: Readonly<Record<string, Handover>>): Sent {
  const all = Object.values(handovers)
  return {
    given: all.filter(({ side }) => side === "given"),
    arriving: all.filter(({ stage }) => stage === "arriving"),
  }
}

export function openedOrShut(
  before: Readonly<Record<string, Handover>>,
  after: readonly Handover[],
): boolean {
  const now = new Map(after.map((each) => [each.sessionId, each]))
  return Object.values(before).some(
    (each) => takesMessages(each) !== takesMessages(now.get(each.sessionId)),
  )
}

export function wishText(wish: HandoverWish, username: string): string {
  switch (wish) {
    case "cancel":
      return "Cancel Handoff"
    case "take_back":
      return `Take Back from ${username}`
    case "hand_back":
      return `Hand Back to ${username}`
  }
}

export function usernameTyped(text: string): string {
  return text.trim().replace(/^@/u, "")
}

export function handoffsRow(
  asks: HandoverAsks,
  handovers: Readonly<Record<string, Handover>>,
  isOpen: boolean,
): { readonly isShown: boolean; readonly waiting: number } {
  const { given, arriving } = handedAround(handovers)
  const waiting = asks.items.length
  return {
    isShown: isOpen || waiting + given.length + arriving.length > 0,
    waiting,
  }
}

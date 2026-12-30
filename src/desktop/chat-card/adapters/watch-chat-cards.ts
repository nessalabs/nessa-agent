import { lastInputWasKey } from "../../adapters/last-input"
import {
  hoverCardTimes,
  noCard,
  shownAt,
  stepCard,
  type HoverCard,
  type HoverCardEvent,
} from "../../model/hover-card"
import type { ChatCardPlace } from "../model/chat-card-mark"
import { betweenThem, followWay, type Point, type Way } from "../model/chat-card-place"

export interface PointedChat {
  readonly key: string
  readonly sessionId: string
  readonly place: ChatCardPlace
  readonly anchor: HTMLElement
  readonly pointer: number | null
  readonly instant: boolean
}

export const chatCardTimes = { restMs: 300, graceMs: 250, stillMs: 80 } as const

const marked = "[data-chat-card]"
const surfaceMark = "[data-chat-card-surface]"
const menuIsOpen =
  '[data-state="open"], [aria-haspopup][aria-expanded="true"], [data-dragging]'

const movesFocus =
  /^(Tab|Home|End|PageUp|PageDown|ArrowUp|ArrowDown|ArrowLeft|ArrowRight)$/

const places: readonly ChatCardPlace[] = ["side", "pointer", "under", "text"]

type Pointed = Omit<PointedChat, "instant">

export function watchChatCards(show: (shown: PointedChat | null) => void): {
  readonly close: () => void
  readonly stop: () => void
} {
  const stopping = new AbortController()
  const numbers = new WeakMap<HTMLElement, number>()
  let numbered = 0
  let card: HoverCard = noCard
  let pointed: Pointed | null = null
  let pressed: HTMLElement | null = null
  let way: Way | null = null
  let last: Point | null = null
  let keyMovesFocus = false
  let timer: ReturnType<typeof setTimeout> | undefined
  let still: ReturnType<typeof setTimeout> | undefined

  const keyOf = (anchor: HTMLElement) => {
    const number = numbers.get(anchor) ?? ++numbered
    numbers.set(anchor, number)
    return `${number} ${anchor.dataset.chatCard ?? ""}`
  }

  const step = (event: HoverCardEvent) => {
    clearTimeout(still)
    const before = card
    card = stepCard(before, event)
    if (card === before) return
    clearTimeout(timer)
    const next = card
    if (next.kind === "wait")
      timer = setTimeout(
        () => step({ kind: "elapse", at: next.at }),
        chatCardTimes.restMs,
      )
    else if (next.kind === "parting")
      timer = setTimeout(
        () => step({ kind: "lapse", at: next.at }),
        chatCardTimes.graceMs,
      )
    else if (next.kind === "idle" && next.warm)
      timer = setTimeout(() => step({ kind: "cool" }), hoverCardTimes.warmMs)
    if (next.kind === "idle") leaving.disconnect()
    else if (before.kind === "idle")
      leaving.observe(document.body, {
        subtree: true,
        childList: true,
        attributeFilter: ["data-chat-card", "inert"],
      })
    const at = shownAt(next)
    if (at === shownAt(before)) return
    show(
      at !== null && pointed !== null
        ? { ...pointed, instant: before.kind !== "wait" }
        : null,
    )
  }

  const gone = () =>
    pointed !== null &&
    (!pointed.anchor.isConnected ||
      pointed.anchor.dataset.chatCard !== pointed.sessionId ||
      pointed.anchor.closest("[inert]") !== null)

  const leaving = new MutationObserver(() => {
    if (card.kind !== "idle" && gone()) step({ kind: "gone", at: card.at })
  })

  const anchorAt = (target: EventTarget | null) =>
    target instanceof Element ? target.closest<HTMLElement>(marked) : null
  const inCard = (target: EventTarget | null) =>
    target instanceof Element && target.closest(surfaceMark) !== null

  const aim = (anchor: HTMLElement, pointer: number | null) => {
    if (anchor === pressed) return
    const sessionId = anchor.dataset.chatCard
    const place = places.find((each) => each === anchor.dataset.chatCardPlace)
    if (!sessionId || !place) return
    if (anchor.matches(menuIsOpen) || anchor.querySelector(menuIsOpen)) return
    const key = keyOf(anchor)
    if (card.kind === "idle" || card.at !== key)
      pointed = { key, sessionId, place, anchor, pointer }
    step({ kind: "enter", at: key })
  }

  const holdOnTheWay = (anchor: HTMLElement | null, pointer: number) => {
    step({ kind: "stay" })
    step({ kind: "part" })
    if (anchor !== null)
      still = setTimeout(() => aim(anchor, pointer), chatCardTimes.stillMs)
  }

  const follow = (event: PointerEvent) => {
    if (event.pointerType === "touch") return
    clearTimeout(still)
    const { target, clientX } = event
    const point = { x: clientX, y: event.clientY }
    const surface =
      shownAt(card) === null
        ? null
        : (document.querySelector(surfaceMark)?.getBoundingClientRect() ?? null)
    way = followWay(way, point, surface)
    const anchor = anchorAt(target)
    if (pressed !== null && anchor !== pressed) pressed = null
    if (event.buttons !== 0) return
    if (inCard(target)) return step({ kind: "stay" })
    if (way.toCard && anchor !== pointed?.anchor) return holdOnTheWay(anchor, clientX)
    if (anchor !== null) return aim(anchor, clientX)
    const between =
      pointed !== null &&
      surface !== null &&
      betweenThem(point, pointed.anchor.getBoundingClientRect(), surface)
    step({ kind: between ? "stay" : "part" })
  }

  const movedFrom = ({ clientX, clientY }: PointerEvent) =>
    last === null || last.x !== clientX || last.y !== clientY

  const listen = <K extends keyof DocumentEventMap>(
    kind: K,
    heard: (event: DocumentEventMap[K]) => void,
  ) =>
    document.addEventListener(kind, heard, {
      capture: true,
      passive: true,
      signal: stopping.signal,
    })

  listen("pointerover", (event) => {
    if (card.kind !== "idle" || movedFrom(event)) follow(event)
  })
  listen("pointermove", (event) => {
    if (card.kind === "wait" && pointed !== null && pointed.pointer !== null)
      pointed = { ...pointed, pointer: event.clientX }
    else if (card.kind === "idle") {
      if (movedFrom(event)) follow(event)
    } else follow(event)
    last = { x: event.clientX, y: event.clientY }
  })
  listen("pointerout", (event) => {
    if (event.relatedTarget === null) step({ kind: "part" })
  })
  listen("pointerdown", (event) => {
    if (inCard(event.target)) return
    pressed = anchorAt(event.target)
    step({ kind: "select" })
  })
  listen("contextmenu", (event) => {
    pressed = anchorAt(event.target)
    step({ kind: "shut" })
  })
  listen("dragstart", () => step({ kind: "shut" }))
  listen("focusin", ({ target }) => {
    if (inCard(target) || !lastInputWasKey()) return
    const anchor = anchorAt(target)
    if (keyMovesFocus && anchor !== null && anchor === target) aim(anchor, null)
    else step({ kind: "leave" })
  })
  listen("keydown", ({ key, target }) => {
    keyMovesFocus = movesFocus.test(key)
    if (key === "Escape") {
      if (card.kind !== "idle") pressed = pointed?.anchor ?? null
      step({ kind: "shut" })
    } else if ((key === "Enter" || key === " ") && !inCard(target))
      step({ kind: "select" })
  })
  listen("scroll", ({ target }) => {
    if (target instanceof Node && pointed !== null && target.contains(pointed.anchor))
      step({ kind: "shut" })
  })
  const shut = () => step({ kind: "shut" })
  window.addEventListener("resize", shut, { signal: stopping.signal })
  window.addEventListener("blur", shut, { signal: stopping.signal })

  return {
    close: () => step({ kind: "select" }),
    stop: () => {
      stopping.abort()
      leaving.disconnect()
      clearTimeout(timer)
      clearTimeout(still)
    },
  }
}

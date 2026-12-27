import { historyNotices, UsageLimitCard } from "../../../../conversation"
import {
  offersAuthenticationRecovery,
  signInProvider,
} from "../../../../provider-authentication/model/recovery"
import {
  memo,
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
  type RefObject,
} from "react"
import { createPortal, flushSync } from "react-dom"
import { curveToken, durationToken } from "../../../adapters/motion"
import { IconButton } from "../../../ui/icon-button"
import {
  loadEarlier,
  retryTranscript,
  setUsageLimitAutoContinue,
} from "../../adapters/store/commands"
import { VirtualStack, type VirtualStackHandle } from "@nessa-ui/react/virtual-stack"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import {
  selectChatPlace,
  selectAnswer,
  selectOutbox,
  selectTranscriptFailure,
} from "../../adapters/store/selectors"
import { answeredElsewhere, answering } from "../../application/workspace-state"
import {
  useRememberedSession,
  useRememberedTranscript,
  useRememberedValue,
} from "../../adapters/store/remembered-session"
import { ProviderSignIn } from "./provider-sign-in"
import { OpeningRefused } from "./opening-refused"
import { PlanInChat, useTravelToPlan } from "./plan-in-chat"
import { FolderAskCard } from "./folder-ask-card"
import { PublishAskCard } from "./publish-ask-card"
import { ApprovalCard } from "./approval-card"
import { LiveRow } from "./live-row"
import { Message } from "./message"
import { QuestionCard } from "./question-card"
import { OwnerAsk } from "./owner-ask"
import { type Message as MessageValue, refusedOpening } from "../../model/transcript"
import { TranscriptHeading } from "./transcript-heading"
import { useTranscriptViewPreference } from "../../adapters/storage/transcript-view-preference"
import "./transcript.css"
import { useTurnVisit } from "./turn-visit"
import { QuoteSelection } from "./quote-selection"
import { readFailureCopy } from "../failure-copy"
import { watchToolDisclosure } from "./tool-disclosure"
import { isAppPluginId } from "../../../widgets"
import {
  growingRow,
  isUnread,
  newestUnread,
  rowGroup,
  shownRows,
  type TranscriptRow,
} from "./unread-turns"

const noMessages: readonly MessageValue[] = []

/**
 * A pure authentication refusal keeps its mark on the transcript. The pane
 * draws that mark only once the sign-in card is gone — a local retry hides
 * the card without a new gateway view. An independent required-work failure
 * stays beside the card.
 */
function shownWhileRecovery(message: MessageValue, refusalId: string): MessageValue {
  if (message.role === "note" || !message.terminal || message.requiredWorkFailed === true)
    return message
  if (message.executionId !== refusalId) return message
  return { ...message, terminal: undefined }
}

/**
 * A pure usage limit keeps its mark on the transcript. The pane draws that
 * mark only when independent required work also failed. The card is the
 * limit's own notice.
 */
function shownWhileUsageLimit(message: MessageValue, executionId: string): MessageValue {
  if (message.role === "note" || !message.terminal || message.requiredWorkFailed === true)
    return message
  if (message.executionId !== executionId) return message
  return { ...message, terminal: undefined }
}

function latestTurn(messages: readonly MessageValue[]) {
  for (let index = messages.length - 1; index >= 0; index -= 1) {
    const message = messages[index]
    if (message && (message.role === "user" || message.role === "agent")) return message
  }
  return undefined
}

/** How close to the end the reader must be for a growing reply to keep them there. */
const pinnedWithin = 24

/**
 * How far from the end, as a share of the screen, the reader must be before
 * the way back to the latest is offered: a nudge past the end is not away.
 */
const awayScreens = 0.5

const placeJump = (button: ReactNode, slot: HTMLElement | null) =>
  slot ? createPortal(button, slot) : button

/** How far `scroller` is from showing its end, in pixels. */
const distanceFromEnd = (scroller: HTMLElement) =>
  scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight

/**
 * Beyond this many screens from the end, a return to the latest lands one
 * screen short at once and moves only that last screen: passing through
 * everything between would draw every turn on the way.
 */
const returnScreens = 2

/** Conversations whose measured message heights are kept for when they open again. */
const keptSizes = 16
const sizesByChat = new Map<string, Map<string, number>>()
/**
 * The measured heights of one conversation's messages in one view, kept past
 * its transcript closing, so opening it again places every message at its
 * real height at once. The least recently opened go first.
 */
function sizesFor(chat: string): Map<string, number> {
  const kept = sizesByChat.get(chat) ?? new Map<string, number>()
  sizesByChat.delete(chat)
  sizesByChat.set(chat, kept)
  for (const old of sizesByChat.keys()) {
    if (sizesByChat.size <= keptSizes) break
    sizesByChat.delete(old)
  }
  return kept
}
/** How long after it is first drawn a message still counts as arriving: past its entrance. */
const entranceWindow = 1000

const messageKey = (message: MessageValue) => message.id
const rowKey = (row: TranscriptRow) => row.id

const streamPause = 250

const rowMargin = 16

type RowAlign = "top" | "bottom" | "stay"

function rowAlign(scroller: HTMLElement, row: HTMLElement): RowAlign {
  const frame = scroller.getBoundingClientRect()
  const box = row.getBoundingClientRect()
  if (
    box.top - rowMargin < frame.top ||
    box.height + 2 * rowMargin > scroller.clientHeight
  )
    return "top"
  return box.bottom + rowMargin > frame.bottom ? "bottom" : "stay"
}

function rowOffset(
  scroller: HTMLElement,
  row: HTMLElement,
  align: RowAlign,
  stay: number,
  above: number,
): number {
  const frame = scroller.getBoundingClientRect()
  const box = row.getBoundingClientRect()
  const wanted =
    align === "top"
      ? scroller.scrollTop + box.top - frame.top - above
      : align === "bottom"
        ? scroller.scrollTop + box.bottom - frame.top + rowMargin - scroller.clientHeight
        : stay
  return Math.max(0, Math.min(scroller.scrollHeight - scroller.clientHeight, wanted))
}

const runsAnApp = new WeakMap<MessageValue, boolean>()
/**
 * Whether a message draws an MCP app in a frame. A frame's page is the app's
 * own, so drawing the row again would reload it and lose what the person did
 * there: such rows stay drawn wherever the reader scrolls.
 */
function drawsAppFrame(message: MessageValue): boolean {
  let answer = runsAnApp.get(message)
  if (answer === undefined) {
    answer = message.parts.some(
      (part) => part.kind === "widget" && isAppPluginId(part.widget.plugin),
    )
    runsAnApp.set(message, answer)
  }
  return answer
}

function placesPlan(message: MessageValue, executionId: string | undefined): boolean {
  return (
    executionId !== undefined &&
    message.role === "agent" &&
    message.plan === executionId &&
    message.working !== true
  )
}

function workingPlan(messages: readonly MessageValue[]): string | undefined {
  for (let at = messages.length - 1; at >= 0; at -= 1) {
    const message = messages[at]
    if (
      message?.role === "agent" &&
      message.working === true &&
      message.plan !== undefined
    )
      return message.plan
  }
  return undefined
}

const noKeys: readonly string[] = []

/**
 * A session's conversation, read top to bottom: its heading, its messages,
 * what the agent is doing, and what it waits on. It subscribes to this one
 * session's transcript only, so a reply streaming into another pane never
 * renders it.
 *
 * Opening lands on the latest message. While the reader is at the end, a
 * growing reply, a new message, or a pane resized by a split keeps them
 * there; scrolled up to read, they stay put. A tool they open or close keeps
 * the clicked header where it is and opens downward (`tool-disclosure.ts`).
 * Scrolled back near the top of a long conversation, its earlier turns load
 * above what is shown, and what the reader was reading stays where it was.
 */
export const Transcript = memo(function Transcript({
  sessionId,
  scrollRef,
  onHeadingVisible,
  jumpSlot = null,
  own = true,
}: {
  sessionId: string
  /** Set when this conversation replaces the home that sent its first message. */
  scrollRef: RefObject<HTMLDivElement | null>
  /** Reports whether the heading's title is in view, so the pane's header need not repeat it. */
  onHeadingVisible: (visible: boolean) => void
  /** The tray row's right end, when the tray shows: the way back to the latest sits there. */
  jumpSlot?: HTMLElement | null
  /**
   * Whether the viewer owns the chat (`model/viewer.ts`): only its owner is
   * offered the usage limit, a sign-in, questions, the owner's ask and reviews.
   */
  own?: boolean
}) {
  const dispatch = useWorkspaceDispatch()
  const transcript = useRememberedTranscript(sessionId)
  const liveOutbox = useWorkspaceSelector((state) => selectOutbox(state, sessionId))
  const outbox = useRememberedValue(sessionId, liveOutbox)
  const liveFailure = useWorkspaceSelector((state) =>
    selectTranscriptFailure(state, sessionId),
  )
  const failure = useRememberedValue(sessionId, liveFailure)
  const model = useRememberedSession(sessionId)?.model
  const asksForFolder = useWorkspaceSelector(
    (state) => !!selectChatPlace(state, sessionId)?.folderAsk,
  )
  const waitsForApproval = useWorkspaceSelector((state) =>
    Boolean(
      transcript?.approvals.some(({ id }) => {
        const answer = selectAnswer(state, sessionId, id)
        return !answering(answer, id) && !answeredElsewhere(answer, id)
      }),
    ),
  )
  const [view] = useTranscriptViewPreference()
  const provider = signInProvider(transcript?.agent)
  const recoveryShown =
    provider !== undefined &&
    offersAuthenticationRecovery(
      transcript?.authenticationRefusal,
      transcript?.latestInputId,
      outbox,
    )
  const openingRefused =
    transcript?.openingRefused === true ||
    (outbox ?? []).some((message) => refusedOpening(message.delivery))
  const refusalCard = own && transcript?.agent !== undefined && openingRefused
  const titleRef = useRef<HTMLHeadingElement>(null)
  // The turns' window: it owns whether the reader follows the end, and where
  // they are when anything above them changes (`@nessa-ui/react/virtual-stack`).
  const stack = useRef<VirtualStackHandle>(null)
  /** Told by the stack after each of its passes; set while the scroller is watched. */
  const layoutChanged = useRef<(() => void) | null>(null)
  const onLayout = useCallback(() => layoutChanged.current?.(), [])
  // Messages there when the conversation first showed stay put; later ones rise
  // into place. Messages already on screen before it loaded — sent while it was
  // read — stay put too, and so do earlier turns loaded above them.
  const shownBefore = useRef<readonly MessageValue[]>(noMessages)
  // Set once, when the conversation first loads; the same on any render after.
  const stayPut = useRef<ReadonlySet<string> | null>(null)
  // Whether the reader is far enough from the end to be offered the way back.
  const [away, setAway] = useState(false)
  const jump = useRef<HTMLButtonElement>(null)
  const lastWheel = useRef<number | null>(null)
  const nearFirstShown = useRef<((near: boolean) => void) | null>(null)
  const report = useRef(onHeadingVisible)
  report.current = onHeadingVisible

  // The header shows the title only once the heading's own has scrolled away.
  useLayoutEffect(() => {
    const scroller = scrollRef.current
    const title = titleRef.current
    if (!scroller || !title) return
    const observer = new IntersectionObserver(
      ([entry]) => report.current(entry.isIntersecting),
      { root: scroller, rootMargin: "-4px 0px 0px 0px" },
    )
    observer.observe(title)
    return () => observer.disconnect()
  }, [scrollRef])

  useLayoutEffect(() => {
    const scroller = scrollRef.current
    if (!scroller) return
    let active = true
    const measure = () => {
      setAway(distanceFromEnd(scroller) > scroller.clientHeight * awayScreens)
      nearFirstShown.current?.(scroller.scrollTop < scroller.clientHeight)
    }
    // A tool disclosure holds the end still for its own motion; once it has
    // finished, where the reader is decides whether a later growth follows
    // (`tool-disclosure.ts`).
    const stopWatchingDisclosure = watchToolDisclosure(scroller, () => {
      if (!active) return
      stack.current?.recheck()
      measure()
    })
    // What follows the turns growing (the live row, a question, a review) or
    // the pane resizing: the window's pass notes a move the scroll event has
    // not reported yet, so it never pulls a reader back, then keeps the end
    // shown for a reader following it.
    const view = scroller.ownerDocument.defaultView ?? window
    let frame = 0
    const observer = new ResizeObserver(() => {
      if (!active || frame) return
      frame = view.requestAnimationFrame(() => {
        frame = 0
        if (!active) return
        stack.current?.settle()
        measure()
      })
    })
    layoutChanged.current = () => {
      if (active) measure()
    }
    const inner = scroller.firstElementChild
    const watched = new Set<Element>()
    const follow = () => {
      const now = new Set<Element>([scroller])
      for (const child of inner?.children ?? [])
        if (!(child instanceof HTMLElement) || child.dataset.slot !== "virtual-stack")
          now.add(child)
      for (const box of watched) if (!now.has(box)) observer.unobserve(box)
      for (const box of now)
        if (!watched.has(box))
          observer.observe(box, box === scroller ? { box: "border-box" } : undefined)
      watched.clear()
      for (const box of now) watched.add(box)
    }
    follow()
    const arrivals = new MutationObserver(follow)
    if (inner) arrivals.observe(inner, { childList: true })
    const noteWheel = (event: WheelEvent) => {
      lastWheel.current = Math.max(lastWheel.current ?? event.timeStamp, event.timeStamp)
    }
    scroller.addEventListener("wheel", noteWheel, { capture: true, passive: true })
    scroller.addEventListener("scroll", measure, { passive: true })
    return () => {
      active = false
      if (frame) view.cancelAnimationFrame(frame)
      layoutChanged.current = null
      stopWatchingDisclosure()
      arrivals.disconnect()
      observer.disconnect()
      scroller.removeEventListener("wheel", noteWheel, true)
      lastWheel.current = null
      scroller.removeEventListener("scroll", measure)
    }
  }, [scrollRef])

  // Back at the end the button goes; the keyboard stays in the conversation, not on nothing.
  useEffect(() => {
    const scroller = scrollRef.current
    if (away || !scroller) return
    // This transcript's own button: another pane's keeps its focus.
    if (jump.current && scroller.ownerDocument.activeElement === jump.current)
      scroller.focus({ preventScroll: true })
  }, [away, scrollRef])

  const returning = useRef<(() => void) | null>(null)
  useEffect(() => () => returning.current?.(), [])
  const travel = useCallback(
    (edge: "start" | "end" | HTMLElement, context = 0) => {
      const scroller = scrollRef.current
      if (!scroller) return
      returning.current?.()
      const view = scroller.ownerDocument.defaultView ?? window
      const nearest = edge instanceof HTMLElement ? rowAlign(scroller, edge) : "stay"
      const align = context > 0 && nearest === "bottom" ? "top" : nearest
      const above = Math.max(rowMargin, scroller.clientHeight * context)
      const stay = scroller.scrollTop
      const target = () =>
        edge === "end"
          ? scroller.scrollHeight - scroller.clientHeight
          : edge === "start"
            ? 0
            : rowOffset(scroller, edge, align, stay, above)
      const interrupts = ["touchstart", "pointerdown", "keydown"] as const
      let frame = 0
      let quiet = 0
      let landed = false
      const wheelBeforeJump = lastWheel.current
      let previousWheel =
        wheelBeforeJump !== null && view.performance.now() - wheelBeforeJump < streamPause
          ? wheelBeforeJump
          : null
      let holding = false
      const finish = () => {
        view.cancelAnimationFrame(frame)
        view.clearTimeout(quiet)
        for (const type of interrupts) scroller.removeEventListener(type, finish)
        scroller.removeEventListener("wheel", onWheel)
        scroller.removeEventListener("scroll", hold)
        if (returning.current === finish) returning.current = null
      }
      const quieted = () => {
        holding = false
      }
      const onWheel = (event: WheelEvent) => {
        if (previousWheel === null || event.timeStamp - previousWheel >= streamPause) {
          finish()
          return
        }
        previousWheel = Math.max(previousWheel, event.timeStamp)
        holding = true
        if (event.cancelable) event.preventDefault()
        view.clearTimeout(quiet)
        quiet = view.setTimeout(quieted, streamPause)
      }
      const lost = () => edge instanceof HTMLElement && !edge.isConnected
      const hold = () => {
        if (!landed || !holding) return
        if (lost()) {
          finish()
          return
        }
        const to = target()
        if (Math.abs(scroller.scrollTop - to) > 1) scroller.scrollTop = to
      }
      const land = () => {
        landed = true
        view.cancelAnimationFrame(frame)
        if (edge === "end") stack.current?.follow()
        if (previousWheel === null) finish()
      }
      for (const type of interrupts)
        scroller.addEventListener(type, finish, { passive: true })
      scroller.addEventListener("wheel", onWheel, { passive: false })
      scroller.addEventListener("scroll", hold, { passive: true })
      returning.current = finish
      const duration = durationToken(scroller, "--desktop-slow")
      if (duration === 0) {
        scroller.scrollTop = target()
        land()
        return
      }
      const ease = curveToken(scroller, "--desktop-out")
      const near = scroller.clientHeight * returnScreens
      if (edge === "end" && distanceFromEnd(scroller) > near)
        scroller.scrollTop = scroller.scrollHeight - near
      if (edge === "start" && scroller.scrollTop > near) scroller.scrollTop = near
      if (edge instanceof HTMLElement && Math.abs(target() - scroller.scrollTop) > near)
        scroller.scrollTop = target() + (target() > scroller.scrollTop ? -near : near)
      let from: number | null = null
      const started = view.performance.now()
      const step = (now: number) => {
        if (lost()) {
          finish()
          return
        }
        const progress = Math.min(1, (now - started) / duration)
        const to = target()
        from ??= scroller.scrollTop
        scroller.scrollTop = from + (to - from) * ease(progress)
        if (progress < 1) frame = view.requestAnimationFrame(step)
        else land()
      }
      frame = view.requestAnimationFrame(step)
    },
    [scrollRef],
  )
  const returnToLatest = useCallback(() => travel("end"), [travel])
  useTravelToPlan(travel)

  // The person's own new message brings the chat back to its newest turn, as
  // sending does in any chat: what they sent and its answer are what they read
  // next. Only a message added here counts: a conversation opened with one
  // still on its way stays where it opens.
  const sent = useRef<{ sessionId: string; keys: ReadonlySet<string> }>({
    sessionId,
    keys: new Set(outbox.map(messageKey)),
  })
  useEffect(() => {
    const before = sent.current
    const keys = new Set(outbox.map(messageKey))
    sent.current = { sessionId, keys }
    if (before.sessionId !== sessionId) return
    // A message leaving the outbox is no send; only one not seen before is.
    if (![...keys].some((key) => !before.keys.has(key))) return
    if (stack.current?.following()) return
    returnToLatest()
  }, [outbox, sessionId, returnToLatest])

  // The source's conversation, then what the person sent that it does not hold yet.
  const held = transcript?.messages ?? noMessages
  const refusalId = recoveryShown ? transcript?.authenticationRefusal : undefined
  // A message still on its way is the latest turn, so the card follows it.
  const usageLimitTurn = latestTurn(outbox.length > 0 ? outbox : held)
  const usageLimit = usageLimitTurn?.usageLimit === undefined ? undefined : usageLimitTurn
  const messages = useMemo(() => {
    const combined = outbox.length === 0 ? held : [...held, ...outbox]
    const recovered =
      refusalId === undefined
        ? combined
        : combined.map((message) => shownWhileRecovery(message, refusalId))
    if (usageLimit === undefined || usageLimit.requiredWorkFailed === true)
      return recovered
    return recovered.map((message) =>
      shownWhileUsageLimit(message, usageLimit.executionId ?? ""),
    )
  }, [held, outbox, refusalId, usageLimit])
  const keptRowsRef = useRef(noKeys)
  const planWhileWorking = useMemo(() => workingPlan(messages), [messages])
  const planExecution = transcript?.plan?.turnId
  const keptRows = useMemo(() => {
    const found = messages
      .filter((message) => drawsAppFrame(message) || placesPlan(message, planExecution))
      .map(messageKey)
    const was = keptRowsRef.current
    if (found.length === was.length && found.every((key, at) => key === was[at]))
      return was
    return found
  }, [messages, planExecution])
  keptRowsRef.current = keptRows
  if (stayPut.current === null && transcript) {
    // Initial content and messages already shown while the read was pending
    // stay put. Later additions have their own entrance.
    stayPut.current = new Set(
      [...shownBefore.current, ...messages].map((message) => message.id),
    )
  } else if (stayPut.current !== null) {
    // Earlier turns loaded above the first one shown are not new.
    const oldest = shownBefore.current[0]?.id
    const at = messages.findIndex((message) => message.id === oldest)
    for (const message of messages.slice(0, Math.max(at, 0)))
      (stayPut.current as Set<string>).add(message.id)
    let newestShown = -1
    for (const message of shownBefore.current)
      if (
        (message.role === "user" || message.role === "agent") &&
        message.turn !== undefined
      )
        newestShown = Math.max(newestShown, message.turn)
    for (const message of messages)
      if (
        (message.role === "user" || message.role === "agent") &&
        message.turn !== undefined &&
        message.turn < newestShown
      )
        (stayPut.current as Set<string>).add(message.id)
  }
  // What is on screen, recorded once committed: a render React lets go shows nothing.
  useLayoutEffect(() => {
    shownBefore.current = messages
  }, [messages])
  const loaded = transcript !== undefined
  const unread = transcript?.history?.earlier === true ? transcript.unread : undefined
  const rows = useMemo(() => shownRows(messages, unread), [messages, unread])
  const edge = newestUnread(unread)

  const edgeKey = useMemo(() => {
    if (edge === null) return null
    const headStarts = unread?.headStarts
    const headStart =
      headStarts !== undefined && Object.hasOwn(headStarts, edge) ? headStarts[edge] : ""
    const state = messages
      .filter(
        (message) =>
          (message.role === "user" || message.role === "agent") && message.turn === edge,
      )
      .map((message) => {
        const status =
          message.role === "agent"
            ? `${message.working ? "w" : "s"}:${message.terminal?.status ?? ""}`
            : ""
        return `${message.role}:${message.id}:${status}`
      })
      .join(",")
    const kind = unread?.heads.includes(edge) ? "h" : "r"
    return `${edge}|${kind}|${headStart}|${state}`
  }, [edge, messages, unread])

  const sessionRef = useRef(sessionId)
  const unreadRef = useRef(unread)
  unreadRef.current = unread
  const edgeRef = useRef(edge)
  edgeRef.current = edge
  const edgeKeyRef = useRef(edgeKey)
  edgeKeyRef.current = edgeKey
  const rowsRef = useRef(rows)
  rowsRef.current = rows
  const wanted = useRef(new Set<number>())
  const nearRef = useRef(false)
  const readingRef = useRef(false)
  const stalledKeyRef = useRef<string | null>(null)
  const attemptRef = useRef(0)
  const earlierFrameRef = useRef<number | null>(null)
  if (sessionRef.current !== sessionId) {
    sessionRef.current = sessionId
    attemptRef.current += 1
    if (earlierFrameRef.current !== null) {
      cancelAnimationFrame(earlierFrameRef.current)
      earlierFrameRef.current = null
    }
    nearRef.current = false
    readingRef.current = false
    stalledKeyRef.current = null
    wanted.current = new Set()
  }
  const [earlierLoading, setEarlierLoading] = useState(false)
  const [growsUp, setGrowsUp] = useState<string | null>(null)
  const pumpRef = useRef<() => void>(() => {})
  const pump = useCallback(() => {
    const places = [...wanted.current]
    const now = unreadRef.current
    if (readingRef.current || !now || !places.some((place) => isUnread(now, place)))
      return
    const startedKey = edgeKeyRef.current
    if (stalledKeyRef.current !== null && startedKey === stalledKeyRef.current) return
    const attempt = (attemptRef.current += 1)
    readingRef.current = true
    setEarlierLoading(true)
    const growing = growingRow(rowsRef.current, now, places)
    if (growing) flushSync(() => setGrowsUp(growing))
    void dispatch(loadEarlier({ sessionId, wanted: places })).then((read) => {
      if (attemptRef.current !== attempt) return
      earlierFrameRef.current = requestAnimationFrame(() => {
        earlierFrameRef.current = null
        if (attemptRef.current !== attempt) return
        readingRef.current = false
        setGrowsUp(null)
        if (read) {
          stalledKeyRef.current = null
          const nextEdge = edgeRef.current
          if (nearRef.current && nextEdge !== null) wanted.current = new Set([nextEdge])
          const nextUnread = unreadRef.current
          if (
            nextUnread &&
            [...wanted.current].some((place) => isUnread(nextUnread, place))
          ) {
            pumpRef.current()
            return
          }
          setEarlierLoading(false)
          return
        }
        if (edgeKeyRef.current !== startedKey) {
          stalledKeyRef.current = null
          const nextEdge = edgeRef.current
          if (nearRef.current && nextEdge !== null) {
            wanted.current = new Set([nextEdge])
            pumpRef.current()
            return
          }
          setEarlierLoading(false)
          return
        }
        stalledKeyRef.current = startedKey
        setEarlierLoading(false)
      })
    })
  }, [dispatch, sessionId])
  pumpRef.current = pump
  useLayoutEffect(() => {
    setEarlierLoading(false)
    setGrowsUp(null)
  }, [sessionId])
  useLayoutEffect(
    () => () => {
      attemptRef.current += 1
      if (earlierFrameRef.current !== null) {
        cancelAnimationFrame(earlierFrameRef.current)
        earlierFrameRef.current = null
      }
      nearRef.current = false
      readingRef.current = false
      stalledKeyRef.current = null
      wanted.current = new Set()
    },
    [],
  )
  useEffect(() => {
    if (edgeKey !== stalledKeyRef.current) stalledKeyRef.current = null
    if (!nearRef.current || edge === null) return
    wanted.current = new Set([edge])
    if (stalledKeyRef.current !== edgeKey) queueMicrotask(() => pumpRef.current())
  }, [edge, edgeKey])
  nearFirstShown.current = (near: boolean) => {
    nearRef.current = near
    const place = near ? edge : null
    const now = wanted.current
    if (place === null ? now.size === 0 : now.size === 1 && now.has(place)) return
    wanted.current = new Set(place === null ? [] : [place])
    if (place !== null && stalledKeyRef.current !== edgeKeyRef.current)
      queueMicrotask(() => pumpRef.current())
  }
  const loadEarlierNow = useCallback(() => {
    const place = edgeRef.current
    if (place === null || readingRef.current) return
    stalledKeyRef.current = null
    wanted.current = new Set([place])
    pumpRef.current()
  }, [])

  const visit = useTurnVisit({
    sessionId,
    rows,
    loaded,
    earlier: edgeKey,
    reading: earlierLoading,
    readEarlier: loadEarlierNow,
    travel,
    scrollRef,
  })
  const kept = useMemo(
    () => (visit.keep.length === 0 ? keptRows : [...keptRows, ...visit.keep]),
    [keptRows, visit.keep],
  )

  const sizes = useMemo(() => sizesFor(`${sessionId}\u0000${view}`), [sessionId, view])
  const holdEnd = useCallback(
    () => scrollRef.current?.hasAttribute("data-disclosure-hold") === true,
    [scrollRef],
  )
  // When each message that arrived while open was first drawn. A row drawn
  // again after scrolling back is not new: only its first entrance rises in.
  const arrived = useRef(new Map<string, number>())
  const drawRow = useCallback(
    (message: TranscriptRow) => {
      let isNew = false
      if (stayPut.current !== null && !stayPut.current.has(message.id)) {
        const now = performance.now()
        const first = arrived.current.get(message.id) ?? now
        arrived.current.set(message.id, first)
        isNew = now - first < entranceWindow
      }
      return (
        <Message
          sessionId={sessionId}
          message={message}
          isNew={isNew}
          view={view}
          refusalCard={refusalCard}
          linkable
        />
      )
    },
    [sessionId, view, refusalCard],
  )

  const unreadNote = failure ? (
    <div className="workspace-transcript-note" role="status">
      <p>{readFailureCopy(failure, "conversation")}</p>
      <button
        type="button"
        className="workspace-button"
        onClick={() => dispatch(retryTranscript({ sessionId }))}
      >
        Try Again
      </button>
    </div>
  ) : null

  return (
    // The way back to the latest sits on the scroller's foot, half over the composer.
    <div className="workspace-transcript-frame" data-split-through>
      <div
        className="workspace-transcript"
        ref={scrollRef}
        tabIndex={-1}
        data-pane-focus
        // The library can picture one screen of this. The workspace's copy
        // leaves the body out (`split-panes-drag.ts`).
        data-split-scroll
        data-transcript-view={view}
        data-older-unread={edge ?? undefined}
      >
        <div className="workspace-transcript-inner">
          <TranscriptHeading
            sessionId={sessionId}
            titleRef={titleRef}
            lease={transcript?.lease}
            hidden={edge !== null}
          />
          {loaded ? null : unreadNote}
          {historyNotices(transcript?.history, { pagesEarlier: true }).map((notice) => (
            <div
              key={notice.kind}
              className="workspace-transcript-note"
              role="status"
              data-history-extent={notice.kind}
            >
              <p>{notice.text}</p>
            </div>
          ))}
          {edge !== null ? (
            <div
              className="workspace-transcript-note"
              role="status"
              data-earlier-turns={earlierLoading ? "loading" : "load"}
            >
              {earlierLoading ? (
                <p>Loading earlier turns…</p>
              ) : (
                <>
                  <p>Earlier turns haven’t loaded yet.</p>
                  <button
                    type="button"
                    className="workspace-button"
                    onClick={loadEarlierNow}
                  >
                    Load Earlier
                  </button>
                </>
              )}
            </div>
          ) : null}
          <VirtualStack
            items={rows}
            getKey={rowKey}
            getGroup={rowGroup}
            scrollRef={scrollRef}
            gap={24}
            followWithin={pinnedWithin}
            holdEnd={holdEnd}
            handleRef={stack}
            onLayout={onLayout}
            growsUp={growsUp}
            sizes={sizes}
            keep={kept}
          >
            {drawRow}
          </VirtualStack>
          {visit.note ? (
            <div
              className="workspace-transcript-note"
              role="status"
              data-linked-message={visit.note}
            >
              <p>
                {visit.note === "finding"
                  ? "Finding the linked message…"
                  : "The linked message couldn’t be found in this chat."}
              </p>
            </div>
          ) : null}
          {loaded ? unreadNote : null}
          {own && usageLimit?.usageLimit ? (
            <UsageLimitCard
              limit={usageLimit.usageLimit}
              enabled={transcript?.usageLimitAutoContinue === true}
              onChange={(enabled) =>
                dispatch(setUsageLimitAutoContinue({ enabled, initiator: "person" }))
              }
            />
          ) : null}
          {own && recoveryShown && provider ? (
            <ProviderSignIn
              key={provider}
              provider={provider}
              sessionId={sessionId}
              refusedText={transcript?.authenticationRefusalText}
            />
          ) : null}
          {refusalCard && transcript?.agent ? (
            <OpeningRefused sessionId={sessionId} agent={transcript.agent} />
          ) : null}
          {transcript?.interactionNotice ? (
            <p
              className="workspace-transcript-notice"
              role="status"
              data-interaction-notice
            >
              {transcript.interactionNotice}
            </p>
          ) : null}
          <LiveRow
            activity={transcript?.activity ?? null}
            after={messages}
            view={view}
            waitsFor={
              !own
                ? undefined
                : transcript?.questions?.length || asksForFolder
                  ? "answer"
                  : waitsForApproval
                    ? "approval"
                    : undefined
            }
          />
          {planWhileWorking !== undefined ? (
            <PlanInChat
              key={planWhileWorking}
              sessionId={sessionId}
              executionId={planWhileWorking}
            />
          ) : null}
          {(own ? (transcript?.questions ?? []) : []).map((question) => (
            <QuestionCard
              key={JSON.stringify([
                question.key ?? null,
                question.executionId,
                question.questionId,
              ])}
              sessionId={sessionId}
              question={question}
            />
          ))}
          {own ? <OwnerAsk sessionId={sessionId} /> : null}
          {own ? <FolderAskCard sessionId={sessionId} /> : null}
          {/* One card for each review, in the order the source lists them:
            each loads, retries and is answered on its own. */}
          {own && model
            ? transcript?.approvals.map((approval) =>
                approval.publish ? (
                  <PublishAskCard
                    key={approval.id}
                    sessionId={sessionId}
                    approval={approval}
                    ask={approval.publish}
                  />
                ) : (
                  <ApprovalCard
                    key={approval.id}
                    sessionId={sessionId}
                    approval={approval}
                    model={model}
                  />
                ),
              )
            : null}
        </div>
        {own ? (
          <QuoteSelection key={sessionId} sessionId={sessionId} surface={scrollRef} />
        ) : null}
      </div>
      {placeJump(
        <IconButton
          ref={jump}
          icon="chevronDown"
          label="Jump to Latest"
          size={jumpSlot ? "md" : "lg"}
          shape="pill"
          className="workspace-jump"
          tooltipSide="above"
          data-placement={jumpSlot ? "inline" : undefined}
          data-hidden={away ? undefined : ""}
          aria-hidden={away ? undefined : true}
          tabIndex={away ? undefined : -1}
          onClick={returnToLatest}
        />,
        jumpSlot,
      )}
    </div>
  )
})

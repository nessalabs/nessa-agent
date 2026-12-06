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
  type CSSProperties,
  type ReactNode,
  type RefObject,
} from "react"
import { createPortal, flushSync } from "react-dom"
import { curveToken, durationToken } from "../../../adapters/motion"
import { IconButton } from "../../../ui/icon-button"
import { SkeletonBar } from "../../../ui/skeleton"
import {
  loadEarlier,
  retryTranscript,
  setUsageLimitAutoContinue,
} from "../../adapters/store/commands"
import { VirtualStack, type VirtualStackHandle } from "@nessa-ui/react/virtual-stack"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectOutbox, selectTranscriptFailure } from "../../adapters/store/selectors"
import {
  useRememberedSession,
  useRememberedTranscript,
  useRememberedValue,
} from "../../adapters/store/remembered-session"
import { ProviderSignIn } from "./provider-sign-in"
import { ApprovalCard } from "./approval-card"
import { LiveRow } from "./live-row"
import { Message } from "./message"
import { QuestionCard } from "./question-card"
import { OwnerAsk } from "./owner-ask"
import { type Message as MessageValue } from "../../model/transcript"
import { TranscriptHeading } from "./transcript-heading"
import { useTranscriptViewPreference } from "../../adapters/storage/transcript-view-preference"
import "./transcript.css"
import { readFailureCopy } from "../failure-copy"
import { watchToolDisclosure } from "./tool-disclosure"
import { isAppPluginId } from "../../../widgets"
import {
  growingRow,
  isUnread,
  rowGroup,
  turnHeight,
  withUnread,
  type TranscriptRow,
  type UnreadRow,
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

/** How long after a failed read of earlier turns the place asks again. */
const earlierRetryMs = 2_000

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

const standInStep = 64
const standInTop = 4
const standInBar = 10
const standInLine = 24
const standInParagraph = 12
const standInSaid = 38
const standInSaidGap = 31
const standInLinesInParagraph = 4

export function standInLines(height: number): number {
  let lines = 0
  while (
    Math.floor(lines / standInLinesInParagraph) * standInParagraph +
      lines * standInLine +
      standInBar <=
    height
  )
    lines += 1
  return lines
}
const fallbackTurnHeight = 360

const topScreens = 3

const streamPause = 250

const standInSize = (row: UnreadRow, height: number) =>
  row.head ? Math.round(height / 2) : height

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
  const [view] = useTranscriptViewPreference()
  const provider = signInProvider(transcript?.agent)
  const recoveryShown =
    provider !== undefined &&
    offersAuthenticationRecovery(
      transcript?.authenticationRefusal,
      transcript?.latestInputId,
      outbox,
    )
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
  const [farUp, setFarUp] = useState(false)
  const jump = useRef<HTMLButtonElement>(null)
  const jumpUp = useRef<HTMLButtonElement>(null)
  const lastWheel = useRef<number | null>(null)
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
    let lastTop = scroller.scrollTop
    let lastHeight: number | null = null
    let rising = false
    const measure = () => {
      setAway(distanceFromEnd(scroller) > scroller.clientHeight * awayScreens)
      const top = scroller.scrollTop
      const height = scroller.scrollHeight
      if (height === lastHeight) {
        if (top < lastTop - 1) rising = true
        else if (top > lastTop + 1) rising = false
      }
      lastTop = top
      lastHeight = height
      setFarUp(rising && top > scroller.clientHeight * topScreens)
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
  useEffect(() => {
    const scroller = scrollRef.current
    if (farUp || !scroller) return
    if (jumpUp.current && scroller.ownerDocument.activeElement === jumpUp.current)
      scroller.focus({ preventScroll: true })
  }, [farUp, scrollRef])

  const returning = useRef<(() => void) | null>(null)
  useEffect(() => () => returning.current?.(), [])
  const travel = useCallback(
    (edge: "start" | "end") => {
      const scroller = scrollRef.current
      if (!scroller) return
      returning.current?.()
      const view = scroller.ownerDocument.defaultView ?? window
      const target = () =>
        edge === "end" ? scroller.scrollHeight - scroller.clientHeight : 0
      const interrupts = ["touchstart", "pointerdown", "keydown"] as const
      let frame = 0
      let quiet = 0
      let landed = false
      const wheelBeforeJump = lastWheel.current
      let previousWheel =
        wheelBeforeJump !== null && view.performance.now() - wheelBeforeJump < streamPause
          ? wheelBeforeJump
          : null
      let streamed = false
      const finish = () => {
        view.cancelAnimationFrame(frame)
        view.clearTimeout(quiet)
        for (const type of interrupts) scroller.removeEventListener(type, finish)
        scroller.removeEventListener("wheel", onWheel)
        scroller.removeEventListener("scroll", hold)
        if (returning.current === finish) returning.current = null
      }
      const quieted = () => {
        previousWheel = null
        if (landed) finish()
      }
      const onWheel = (event: WheelEvent) => {
        if (previousWheel === null || event.timeStamp - previousWheel >= streamPause) {
          finish()
          return
        }
        previousWheel = Math.max(previousWheel, event.timeStamp)
        streamed = true
        if (event.cancelable) event.preventDefault()
        view.clearTimeout(quiet)
        quiet = view.setTimeout(quieted, streamPause)
      }
      const hold = () => {
        if (!landed || !streamed) return
        const to = target()
        if (Math.abs(scroller.scrollTop - to) > 1) scroller.scrollTop = to
      }
      const land = () => {
        landed = true
        view.cancelAnimationFrame(frame)
        if (edge === "end") stack.current?.follow()
        if (previousWheel === null) finish()
      }
      if (previousWheel !== null) quiet = view.setTimeout(quieted, streamPause)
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
      let from: number | null = null
      const started = view.performance.now()
      const step = (now: number) => {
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
  const returnToStart = useCallback(() => travel("start"), [travel])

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
  const appRowsRef = useRef(noKeys)
  const appRows = useMemo(() => {
    const found = messages.filter(drawsAppFrame).map(messageKey)
    const was = appRowsRef.current
    if (found.length === was.length && found.every((key, at) => key === was[at]))
      return was
    return found
  }, [messages])
  appRowsRef.current = appRows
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
  const rows = useMemo(() => withUnread(messages, unread), [messages, unread])

  const unreadRef = useRef(unread)
  unreadRef.current = unread
  const rowsRef = useRef(rows)
  rowsRef.current = rows
  const wanted = useRef(new Set<number>())
  const readingRef = useRef(false)
  const [growsUp, setGrowsUp] = useState<string | null>(null)
  const retryEarlier = useRef<ReturnType<typeof setTimeout>>(undefined)
  const pumpRef = useRef<() => void>(() => {})
  const pump = useCallback(() => {
    const places = [...wanted.current]
    const now = unreadRef.current
    if (readingRef.current || !now || !places.some((place) => isUnread(now, place)))
      return
    readingRef.current = true
    const growing = growingRow(rowsRef.current, now, places)
    if (growing) flushSync(() => setGrowsUp(growing))
    void dispatch(loadEarlier({ sessionId, wanted: places })).then((read) =>
      requestAnimationFrame(() => {
        readingRef.current = false
        setGrowsUp(null)
        if (read) pumpRef.current()
        else retryEarlier.current = setTimeout(() => pumpRef.current(), earlierRetryMs)
      }),
    )
  }, [dispatch, sessionId])
  pumpRef.current = pump
  useEffect(() => () => clearTimeout(retryEarlier.current), [])
  const want = useCallback((place: number, shown: boolean) => {
    if (!shown) {
      wanted.current.delete(place)
      return
    }
    wanted.current.add(place)
    queueMicrotask(() => pumpRef.current())
  }, [])

  const sizes = useMemo(() => sizesFor(`${sessionId}\u0000${view}`), [sessionId, view])
  const standInHeight = useMemo(
    () =>
      Math.max(
        standInStep,
        Math.round(turnHeight(rows, sizes, 24, fallbackTurnHeight) / standInStep) *
          standInStep,
      ),
    [rows, sizes],
  )
  for (const row of rows)
    if (row.role === "unread" && !sizes.has(row.id))
      sizes.set(row.id, standInSize(row, standInHeight))
  const holdEnd = useCallback(
    () => scrollRef.current?.hasAttribute("data-disclosure-hold") === true,
    [scrollRef],
  )
  // When each message that arrived while open was first drawn. A row drawn
  // again after scrolling back is not new: only its first entrance rises in.
  const arrived = useRef(new Map<string, number>())
  const drawRow = useCallback(
    (message: TranscriptRow) => {
      if (message.role === "unread")
        return <UnreadTurn row={message} height={standInHeight} want={want} />
      let isNew = false
      if (stayPut.current !== null && !stayPut.current.has(message.id)) {
        const now = performance.now()
        const first = arrived.current.get(message.id) ?? now
        arrived.current.set(message.id, first)
        isNew = now - first < entranceWindow
      }
      return <Message sessionId={sessionId} message={message} isNew={isNew} view={view} />
    },
    [sessionId, view, standInHeight, want],
  )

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
      >
        <div className="workspace-transcript-inner">
          <TranscriptHeading
            sessionId={sessionId}
            titleRef={titleRef}
            lease={transcript?.lease}
          />
          {failure && !loaded ? (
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
          ) : null}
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
            keep={appRows}
          >
            {drawRow}
          </VirtualStack>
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
          {transcript?.interactionNotice ? (
            <p
              className="workspace-transcript-notice"
              role="status"
              data-interaction-notice
            >
              {transcript.interactionNotice}
            </p>
          ) : null}
          <LiveRow activity={transcript?.activity ?? null} after={messages} view={view} />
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
          {/* One card for each review, in the order the source lists them:
            each loads, retries and is answered on its own. */}
          {own && model
            ? transcript?.approvals.map((approval) => (
                <ApprovalCard
                  key={approval.id}
                  sessionId={sessionId}
                  approval={approval}
                  model={model}
                />
              ))
            : null}
        </div>
      </div>
      <IconButton
        ref={jumpUp}
        icon="chevronUp"
        label="Jump to Top"
        size="lg"
        shape="pill"
        className="workspace-to-top"
        tooltipSide="above"
        data-paired={jumpSlot ? undefined : ""}
        data-hidden={farUp ? undefined : ""}
        aria-hidden={farUp ? undefined : true}
        tabIndex={farUp ? undefined : -1}
        onClick={returnToStart}
      />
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
          data-paired={farUp && !jumpSlot ? "" : undefined}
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

function UnreadTurn({
  row,
  height,
  want,
}: {
  row: UnreadRow
  height: number
  want: (place: number, shown: boolean) => void
}) {
  useEffect(() => {
    want(row.turn, true)
    return () => want(row.turn, false)
  }, [row.turn, want])
  const size = standInSize(row, height)
  const lines = Math.max(
    1,
    standInLines(size - standInTop - (row.head ? 0 : standInSaid + standInSaidGap)),
  )
  return (
    <div
      className="workspace-unread-turn"
      aria-hidden
      data-unread-turn={row.turn}
      data-unread-head={row.head ? "" : undefined}
      style={
        {
          height: size,
          "--stand-in-top": `${standInTop}px`,
          "--stand-in-gap": `${standInLine - standInBar}px`,
          "--stand-in-paragraph": `${standInParagraph}px`,
          "--stand-in-said": `${standInSaid}px`,
          "--stand-in-said-gap": `${standInSaidGap}px`,
        } as CSSProperties
      }
    >
      {row.head ? null : <SkeletonBar data-said />}
      {Array.from({ length: lines }, (_, line) => (
        <SkeletonBar key={line} data-line={line % standInLinesInParagraph} />
      ))}
    </div>
  )
}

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
import { LoadingText } from "@nessa-ui/react/loading-text"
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

/**
 * How far above the screen's top the earlier turns start loading, so a reader
 * scrolling back meets them already there.
 */
const earlierWithin = "1200px"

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
}: {
  sessionId: string
  /** Set when this conversation replaces the home that sent its first message. */
  scrollRef: RefObject<HTMLDivElement | null>
  /** Reports whether the heading's title is in view, so the pane's header need not repeat it. */
  onHeadingVisible: (visible: boolean) => void
  /** The tray row's right end, when the tray shows: the way back to the latest sits there. */
  jumpSlot?: HTMLElement | null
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
  const jump = useRef<HTMLButtonElement>(null)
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
    const measure = () =>
      setAway(distanceFromEnd(scroller) > scroller.clientHeight * awayScreens)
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
    //
    // The boxes watched are the scroller and the stack's siblings, never the
    // stack or the box holding it: the stack's own pass runs inside its rows'
    // resize report and resizes the stack, and a box shallower than those rows
    // changing then is one the browser has to report again in the same frame,
    // which WebKit flags as a ResizeObserver loop. For the same reason this
    // pass runs in the next frame, never inside the observer's callback.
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
    // The turns growing are the stack's to report, not a box to watch: after
    // each of its passes, how far the end is is read again. Reading layout and
    // setting state change nothing inside the resize report it may come from.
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
      // The scroller by its border box: a classic scrollbar coming or going as
      // the turns grow changes its content box inside the stack's report.
      for (const box of now)
        if (!watched.has(box))
          observer.observe(box, box === scroller ? { box: "border-box" } : undefined)
      watched.clear()
      for (const box of now) watched.add(box)
    }
    follow()
    // A sibling arriving (the live row, a card) is watched from when it lands.
    const arrivals = new MutationObserver(follow)
    if (inner) arrivals.observe(inner, { childList: true })
    scroller.addEventListener("scroll", measure, { passive: true })
    return () => {
      active = false
      if (frame) view.cancelAnimationFrame(frame)
      layoutChanged.current = null
      stopWatchingDisclosure()
      arrivals.disconnect()
      observer.disconnect()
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

  // The return under way, if any: cancelling it leaves the reader where it got to.
  const returning = useRef<(() => void) | null>(null)
  useEffect(() => () => returning.current?.(), [])
  const returnToLatest = useCallback(() => {
    const scroller = scrollRef.current
    if (!scroller) return
    returning.current?.()
    const settle = () => {
      returning.current = null
      stack.current?.follow()
    }
    // The stylesheet's duration, zero under reduced motion (`adapters/motion.ts`).
    const duration = durationToken(scroller, "--desktop-slow")
    if (duration === 0) {
      scroller.scrollTop = scroller.scrollHeight
      settle()
      return
    }
    const view = scroller.ownerDocument.defaultView ?? window
    // The stylesheet's curve too, so the return moves as the window does.
    const ease = curveToken(scroller, "--desktop-out")
    if (distanceFromEnd(scroller) > scroller.clientHeight * returnScreens)
      scroller.scrollTop = scroller.scrollHeight - scroller.clientHeight * returnScreens
    // Taken at the first frame, after the window has drawn and settled the
    // rows the jump landed on, so its corrections are not undone.
    let from: number | null = null
    const started = view.performance.now()
    let frame = 0
    // The reader taking the scroll back ends the return where it is.
    const interrupts = ["wheel", "touchstart", "pointerdown", "keydown"] as const
    const cancel = () => {
      view.cancelAnimationFrame(frame)
      for (const type of interrupts) scroller.removeEventListener(type, cancel)
      if (returning.current === cancel) returning.current = null
    }
    const step = (now: number) => {
      const progress = Math.min(1, (now - started) / duration)
      // Aimed at the end as it is now, so a reply growing meanwhile is caught.
      const end = scroller.scrollHeight - scroller.clientHeight
      from ??= scroller.scrollTop
      scroller.scrollTop = from + (end - from) * ease(progress)
      if (progress < 1) frame = view.requestAnimationFrame(step)
      else {
        cancel()
        settle()
      }
    }
    for (const type of interrupts)
      scroller.addEventListener(type, cancel, { passive: true })
    returning.current = cancel
    frame = view.requestAnimationFrame(step)
  }, [scrollRef])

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
  }
  // What is on screen, recorded once committed: a render React lets go shows nothing.
  useLayoutEffect(() => {
    shownBefore.current = messages
  }, [messages])
  const loaded = transcript !== undefined
  const earlier = transcript?.history?.earlier === true

  // Near the top with earlier turns to read, they are asked for. Watched
  // again after each page, so a page that left the place still in reach
  // asks for the next. While a read is under way the first turn may grow at
  // its top as its own earlier part joins it, so the window holds it by its
  // bottom (`firstGrowsUp`).
  const earlierRef = useRef<HTMLDivElement>(null)
  const [reading, setReading] = useState(false)
  const readingRef = useRef(false)
  const [pagesRead, setPagesRead] = useState(0)
  const retryEarlier = useRef<ReturnType<typeof setTimeout>>(undefined)
  useEffect(() => {
    const scroller = scrollRef.current
    const place = earlierRef.current
    if (!earlier || !scroller || !place) return
    const observer = new IntersectionObserver(
      ([entry]) => {
        if (!entry?.isIntersecting || readingRef.current) return
        readingRef.current = true
        // Held by its bottom before the page can land.
        flushSync(() => setReading(true))
        void dispatch(loadEarlier({ sessionId })).then((read) =>
          requestAnimationFrame(() => {
            readingRef.current = false
            setReading(false)
            // A read that failed is asked again a moment on.
            if (read) setPagesRead((count) => count + 1)
            else
              retryEarlier.current = setTimeout(
                () => setPagesRead((count) => count + 1),
                earlierRetryMs,
              )
          }),
        )
      },
      { root: scroller, rootMargin: `${earlierWithin} 0px 0px 0px` },
    )
    observer.observe(place)
    return () => {
      observer.disconnect()
      clearTimeout(retryEarlier.current)
    }
  }, [dispatch, earlier, pagesRead, scrollRef, sessionId])

  const sizes = useMemo(() => sizesFor(`${sessionId}\u0000${view}`), [sessionId, view])
  const holdEnd = useCallback(
    () => scrollRef.current?.hasAttribute("data-disclosure-hold") === true,
    [scrollRef],
  )
  // When each message that arrived while open was first drawn. A row drawn
  // again after scrolling back is not new: only its first entrance rises in.
  const arrived = useRef(new Map<string, number>())
  const drawMessage = useCallback(
    (message: MessageValue) => {
      let isNew = false
      if (stayPut.current !== null && !stayPut.current.has(message.id)) {
        const now = performance.now()
        const first = arrived.current.get(message.id) ?? now
        arrived.current.set(message.id, first)
        isNew = now - first < entranceWindow
      }
      return <Message sessionId={sessionId} message={message} isNew={isNew} view={view} />
    },
    [sessionId, view],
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
          {earlier ? (
            <div
              ref={earlierRef}
              className="workspace-transcript-note"
              data-history-earlier=""
            >
              <LoadingText />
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
            items={messages}
            getKey={messageKey}
            scrollRef={scrollRef}
            gap={24}
            followWithin={pinnedWithin}
            holdEnd={holdEnd}
            handleRef={stack}
            onLayout={onLayout}
            firstGrowsUp={reading}
            sizes={sizes}
            keep={appRows}
          >
            {drawMessage}
          </VirtualStack>
          {usageLimit?.usageLimit ? (
            <UsageLimitCard
              limit={usageLimit.usageLimit}
              enabled={transcript?.usageLimitAutoContinue === true}
              onChange={(enabled) =>
                dispatch(setUsageLimitAutoContinue({ enabled, initiator: "person" }))
              }
            />
          ) : null}
          {recoveryShown && provider ? (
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
          {(transcript?.questions ?? []).map((question) => (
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
          <OwnerAsk sessionId={sessionId} />
          {/* One card for each review, in the order the source lists them:
            each loads, retries and is answered on its own. */}
          {model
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

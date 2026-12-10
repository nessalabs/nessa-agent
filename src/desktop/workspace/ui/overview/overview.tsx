import {
  useCallback,
  useDeferredValue,
  useEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent as ReactKeyboardEvent,
} from "react"
import {
  SegmentedControl,
  SegmentedControlOption,
} from "@nessa-ui/react/segmented-control"
import { StatusGlyph } from "../chrome/status-glyph"
import { EmptyState } from "@nessa-ui/react/empty-state"
import { LoadingText } from "@nessa-ui/react/loading-text"
import { PageHeader } from "@nessa-ui/react/page-header"
import { flushSync } from "react-dom"
import { reducedMotion } from "../../../adapters/motion-preference"
import { useNow } from "../../../../clock"
import { focusAfterPaint, performanceFocusClock } from "../../adapters/dom/focus"
import { isMac } from "../../../adapters/platform"
import { matchesChord } from "../../../model/keyboard"
import {
  approve,
  deny,
  filterOverview,
  openSession,
  openTerminal,
  selectInOverview,
  showOverviewGroup,
  type AnswerOutcome,
} from "../../adapters/store/commands"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
  useWorkspaceStore,
} from "../../adapters/store/hooks"
import {
  selectGlance,
  selectOverviewFilter,
  selectOverviewGroup,
  selectOverviewSelected,
  selectReady,
  selectSession,
  selectTerminal,
  selectTranscript,
} from "../../adapters/store/selectors"
import {
  glanceCounts,
  quietLine,
  quietOf,
  readingOrder,
  sameGlance,
  type AgentsGlance,
  type AgentsGroup,
  type Held,
} from "../../model/overview/agents-glance"
import type { AgentsFilter } from "../../model/overview/filter"
import {
  afterAnswer,
  stepFrom,
  takesAnswerKey,
  type Step,
} from "../../model/overview/walk"
import { AllClear } from "./all-clear"
import { FilterMenu } from "./filter-menu"
import { overviewKeys } from "./overview-keys"
import { RequestRow } from "./request-row"
import { SessionPeek } from "./session-peek"
import { ReplyCaret } from "./reply-pill"
import { SessionRow } from "./session-row"
import { TerminalOverviewRow } from "./terminal-overview-row"
import { TerminalPeek } from "./terminal-peek"
import { ResizeEdge } from "../../../ui/resize-edge"
import { answeredLabels, type OnAnswer, type Settling } from "./settling"
import "./overview.css"

/**
 * The longest a closed row waits for the workspace to stop asking what it
 * answered, before it is let go to show what the workspace holds.
 */
const heldAtMost = 2000

/**
 * How many overview rows mount on each frame after the card has filled.
 * One row: the filter, the count buttons and a request's transcript on the
 * same frame missed the budget (`overview.test.tsx`).
 */
const rowsPerOpenFrame = 1

const steps: Partial<Record<string, Step>> = {
  next: "next",
  previous: "previous",
  first: "first",
  last: "last",
}

/**
 * Every agent at a glance, in the content region: what waits on the person,
 * with each approval answerable where it stands; what is working; what
 * finished unseen — and a peek at the chosen one, beside the list where
 * there is room (`split`) and beneath its row where there is not, to check
 * in on it without opening it. The keyboard walks the list with the arrows
 * (the peek follows), answers with ⌘↩, ⌥⌘↩ and ⌘⌫ — and with ↩ alone on a
 * request that can be allowed now, whose default is Allow once — opens other
 * rows with ↩, and moves on to the next request as each one settles and leaves.
 *
 * What it lists and which session is chosen are the workspace's
 * (`filterOverview`, `selectInOverview`), and an answer is the workspace's
 * own `approve` or `deny`, as from a pane's card: the overview holds only
 * how a row settles in place.
 */
export default function AgentsOverview({
  split,
  listWidth,
  onListWidth,
  onLeave,
}: {
  /** Wide enough for the peek beside the list, as its layer measured before it opened. */
  split: boolean
  /** The list's width beside the peek, as dragged; null for the even split. */
  listWidth: number | null
  onListWidth: (width: number | null) => void
  onLeave: () => void
}) {
  const dispatch = useWorkspaceDispatch()
  const store = useWorkspaceStore()
  const ready = useWorkspaceSelector(selectReady)
  const filter = useWorkspaceSelector(selectOverviewFilter)
  const group = useWorkspaceSelector(selectOverviewGroup)
  const selected = useWorkspaceSelector(selectOverviewSelected)
  const [settling, setSettling] = useState<readonly Settling[]>([])
  const [said, setSaid] = useState("")
  const held = useMemo<readonly Held[]>(
    () =>
      settling.map(({ sessionId, summary }) => ({
        sessionId,
        updatedAt: summary.updatedAt,
      })),
    [settling],
  )
  const now = useNow(60_000)
  // The minute the clock is on. The read itself is finer than the minute, and
  // a second render in that minute would build the glance again (`selectors.ts`).
  const minute = Math.floor(now / 60_000) * 60_000
  const glance = useWorkspaceSelector(
    (state) => selectGlance(state, held, minute),
    sameGlance,
  )
  const order = useMemo(() => readingOrder(glance), [glance])
  // The mount paints the title. The next frame paints the counts as text.
  // The card fills on the frame after that. The filter, the count buttons
  // and one row follow, one frame each. Buttons on the counts frame, the
  // fill sharing a frame with a row, or several rows at once, missed the
  // budget (`overview.test.tsx`).
  const [chrome, setChrome] = useState(false)
  useEffect(() => {
    if (chrome) return
    const frame = requestAnimationFrame(() => {
      flushSync(() => setChrome(true))
    })
    return () => cancelAnimationFrame(frame)
  }, [chrome])
  const [filled, setFilled] = useState(false)
  useEffect(() => {
    if (!chrome || filled) return
    const frame = requestAnimationFrame(() => {
      flushSync(() => setFilled(true))
    })
    return () => cancelAnimationFrame(frame)
  }, [chrome, filled])
  const [drawn, setDrawn] = useState(0)
  const rowCount = order.length
  // The peek beside the list follows the first row, so the frame that draws
  // the row lays out the list alone (`overview.test.tsx`). Committed in the
  // callback, so the render does not slip into the next row's frame.
  const [peekDrawn, setPeekDrawn] = useState(false)
  useEffect(() => {
    if (drawn === 0 || peekDrawn) return
    const frame = requestAnimationFrame(() => {
      flushSync(() => setPeekDrawn(true))
    })
    return () => cancelAnimationFrame(frame)
  }, [drawn, peekDrawn])
  // The workspace keeps a listed session chosen while it lists one (`keepOverviewChoice`).
  const current = selected !== null && order.includes(selected) ? selected : null
  const choose = useCallback(
    (sessionId: string) => dispatch(selectInOverview({ sessionId })),
    [dispatch],
  )
  const setFilter = useCallback(
    (next: AgentsFilter) => dispatch(filterOverview({ filter: next })),
    [dispatch],
  )
  // A count shows its group alone; chosen again, every group.
  const toggleGroup = useCallback(
    (chosen: AgentsGroup) =>
      dispatch(showOverviewGroup({ group: chosen === group ? null : chosen })),
    [dispatch, group],
  )
  const [expanded, setExpanded] = useState<string | null>(null)
  const list = useRef<HTMLDivElement>(null)

  const section = useRef<HTMLElement>(null)
  // The list beside the peek, resized by its edge: the widths as drawn, for
  // the edge to say where it stands, taken as they change (no layout is read
  // for it) — and as they were when a drag or key press began.
  const surface = useRef<HTMLDivElement>(null)
  const side = useRef<HTMLDivElement>(null)
  const [widths, setWidths] = useState({ list: 0, surface: 0 })
  const dragFrom = useRef({ list: 0, surface: 0 })
  useEffect(() => {
    const room = surface.current
    const list = side.current
    if (!room || !list || typeof ResizeObserver === "undefined") return
    const observer = new ResizeObserver(() =>
      setWidths((was) => {
        const now = { list: list.offsetWidth, surface: room.offsetWidth }
        return was.list === now.list && was.surface === now.surface ? was : now
      }),
    )
    observer.observe(room)
    observer.observe(list)
    return () => observer.disconnect()
  }, [])
  const focusItem = useCallback(
    (id: string | null, scroll = true) => {
      const column = list.current
      if (!column) return
      if (id === null) {
        // Nothing left to answer: back to the top, where the list says so.
        column.focus({ preventScroll: true })
        column.closest(".agents-overview-scroll")?.scrollTo({
          top: 0,
          behavior: reducedMotion() ? "auto" : "smooth",
        })
        return
      }
      const item = column.querySelector<HTMLElement>(
        `[data-overview-item="${CSS.escape(id)}"]`,
      )
      // Focused, the row chooses itself (`onFocus`), so the peek follows the
      // keyboard. It is brought into view a frame on, once the frame has laid
      // the page out on its own: scrolling now would make it lay out early.
      if (!item) return choose(id)
      item.focus({ preventScroll: true })
      // The opening land does not scroll: the row is already in view, and
      // scrolling forces a layout on its own frame (`overview.test.tsx`).
      if (!scroll) return
      requestAnimationFrame(() =>
        item.scrollIntoView({
          block: "nearest",
          behavior: reducedMotion() ? "auto" : "smooth",
        }),
      )
    },
    [choose],
  )

  const currentNow = useRef(current)
  currentNow.current = current

  // Opened — from the sidebar, ⇧⌘A or an agent — the keyboard is here, on the
  // current row, once that row is committed. The list arrives a few rows at
  // a time, after the title, so a try on the open commit finds nothing and
  // would give up (`overview.test.tsx`). It waits, and lands once, the frame
  // after the row is there, so the caret never makes the frame that drew the
  // row lay the page out early. A later chunk does not move it again. A
  // cancelled try (StrictMode's second mount, a quick leave) leaves the next
  // to land.
  const landed = useRef<"none" | "column" | "item">("none")
  const cancelLand = useRef<(() => void) | null>(null)
  useEffect(() => () => cancelLand.current?.(), [])
  useEffect(() => {
    if (landed.current === "item" || cancelLand.current !== null || !ready) return
    // The peek's frame is its own. Focusing in it forces a layout beside
    // that paint (`overview.test.tsx`).
    if (drawn > 0 && !peekDrawn) return
    const id = currentNow.current
    const column = list.current
    if (!column) return
    if (landed.current === "column" && (id === null || document.activeElement !== column))
      return
    if (
      id !== null &&
      column.querySelector(`[data-overview-item="${CSS.escape(id)}"]`) === null
    )
      return
    let stop = () => {}
    const cancel = () => {
      stop()
      if (cancelLand.current === cancel) cancelLand.current = null
    }
    // Registered before the next row's paint, so focus does not force layout
    // for a row that another callback just inserted on this same frame.
    stop = focusAfterPaint(
      () => {
        const column = list.current
        if (!column) return null
        const id = currentNow.current
        return id === null
          ? column
          : column.querySelector<HTMLElement>(`[data-overview-item="${CSS.escape(id)}"]`)
      },
      performanceFocusClock,
      () => {
        if (cancelLand.current !== cancel) return
        cancelLand.current = null
        landed.current = currentNow.current === null ? "column" : "item"
      },
    )
    cancelLand.current = cancel
  }, [ready, drawn, peekDrawn, current, focusItem])

  useEffect(() => {
    if (!filled || drawn >= rowCount) return
    // The second row waits until the peek has painted (`overview.test.tsx`).
    if (drawn === 1 && !peekDrawn) return
    const frame = requestAnimationFrame(() => {
      flushSync(() =>
        setDrawn((current) => Math.min(rowCount, current + rowsPerOpenFrame)),
      )
    })
    return () => cancelAnimationFrame(frame)
  }, [filled, drawn, rowCount, peekDrawn])

  const timers = useRef(new Set<number>())
  const watches = useRef(new Set<() => void>())
  // An answer that settles after the overview closed must not start a watch or timer.
  const mounted = useRef(true)
  useEffect(() => {
    const pending = timers.current
    const watching = watches.current
    mounted.current = true
    return () => {
      mounted.current = false
      pending.forEach((timer) => window.clearTimeout(timer))
      watching.forEach((stop) => stop())
    }
  }, [])
  const later = useCallback((ms: number, run: () => void) => {
    const timer = window.setTimeout(() => {
      timers.current.delete(timer)
      run()
    }, ms)
    timers.current.add(timer)
  }, [])

  // When the keyboard last moved on by answering: a press before the person
  // could see where it went is not taken (`takesAnswerKey`). A press is timed
  // from when it was made (`timeStamp`, on `performance.now()`'s clock), not
  // from when the page got to it, so one queued behind other work still counts.
  const movedAt = useRef<number | null>(null)
  const takesKey = useCallback(
    (event: KeyboardEvent) =>
      takesAnswerKey({ repeat: event.repeat, at: event.timeStamp }, movedAt.current),
    [],
  )

  const latest = useRef({ glance, settling })
  latest.current = { glance, settling }

  const open = useCallback(
    (sessionId: string) => {
      // Going to a session is going to the panes (`navigated`).
      dispatch(openSession({ sessionId }))
      onLeave()
    },
    [dispatch, onLeave],
  )

  const openTerminalItem = useCallback(
    (terminalId: string) => {
      dispatch(openTerminal({ terminalId }))
      onLeave()
    },
    [dispatch, onLeave],
  )

  const answer = useCallback<OnAnswer>(
    (summary, approval, option, at) => {
      const choice = option.choice
      const { glance, settling } = latest.current
      if (settling.some((entry) => entry.sessionId === summary.id)) return
      const next = afterAnswer(
        glance.needsYou,
        summary.id,
        new Set(settling.map((entry) => entry.sessionId)),
      )
      // Answered from the overview — by a key on its row, or a click in its
      // peek — the keyboard moves on at once, so a run of requests is
      // answered in a row and focus is never left on a button that goes.
      const focus = document.activeElement
      const here =
        focus === null ||
        focus === document.body ||
        (focus instanceof Node && section.current?.contains(focus) === true)
      const phase = (to: Settling["phase"]) =>
        setSettling((all) =>
          all.map((entry) =>
            entry.sessionId === summary.id ? { ...entry, phase: to } : entry,
          ),
        )
      const release = () =>
        setSettling((all) => all.filter((entry) => entry.sessionId !== summary.id))
      setSettling((all) => [
        ...all,
        { sessionId: summary.id, summary, approval, choice, phase: "answering" },
      ])
      if (here) {
        focusItem(next)
        // Timed from the answering press itself, on the clock a later press is stamped on.
        movedAt.current = at
      }
      const asked =
        choice === "deny"
          ? deny({
              sessionId: summary.id,
              approvalId: approval.id,
              initiator: "person",
              optionId: option.id,
            })
          : approve({
              sessionId: summary.id,
              approvalId: approval.id,
              scope: choice,
              initiator: "person",
              optionId: option.id,
            })
      void dispatch(asked).then((outcome: AnswerOutcome) => {
        if (!mounted.current) return
        // Refused, not confirmed, already on its way from a pane, or no longer
        // asked: the row comes back as the workspace holds it — asking again,
        // saying why (`selectAnswer`), or moved on.
        if (outcome !== "sent") {
          release()
          return
        }
        // Taken: what became of it is said to a screen reader, and the row
        // waits, quiet, until the source moves its session on — "sent" can
        // come before the session's own move — so it never springs back into
        // Needs you. Then it is placed in its current group immediately.
        // An update that never comes lets it go after `heldAtMost`, shown
        // as the workspace holds it.
        phase("leaving")
        setSaid(`${answeredLabels[choice]}: ${summary.title}`)
        // Still where it was: the session waits on the person (what lists it
        // in Needs you) and asks nothing new — the approval it let go can
        // arrive before the session's own move on.
        const asks = () => {
          const state = store.getState()
          const asked = selectTranscript(state, summary.id)?.approvals ?? []
          return (
            selectSession(state, summary.id)?.status === "needs-you" &&
            asked.every((each) => each.id === approval.id)
          )
        }
        if (!asks()) return release()
        const done = () => {
          if (!watches.current.delete(stop)) return
          stop()
          release()
        }
        const stop = store.subscribe(() => {
          if (!asks()) done()
        })
        watches.current.add(stop)
        later(heldAtMost, done)
      })
    },
    [dispatch, focusItem, later, store],
  )

  const onKeyDown = (event: ReactKeyboardEvent<HTMLElement>) => {
    // A menu opened from the list (the filter) is portalled elsewhere in the
    // page but bubbles here through React: its keys are its own.
    if (!(event.target instanceof Node) || !event.currentTarget.contains(event.target))
      return
    const binding = overviewKeys.find((candidate) =>
      matchesChord(event.nativeEvent, candidate.chord, isMac),
    )
    if (!binding) return
    if (binding.command === "reply") {
      event.preventDefault()
      const from =
        event.target instanceof HTMLElement
          ? event.target.closest<HTMLElement>("[data-overview-item]")?.dataset
              .overviewItem
          : undefined
      const to = from ?? current
      if (to !== null && to !== undefined) {
        if (selectTerminal(store.getState(), to) !== undefined) {
          openTerminalItem(to)
        } else {
          reply(to)
        }
      }
      return
    }
    const step = steps[binding.command]
    if (!step) return
    event.preventDefault()
    // From the item the keyboard is in; from before the first when it rests on the list.
    const from =
      event.target instanceof HTMLElement
        ? (event.target.closest<HTMLElement>("[data-overview-item]")?.dataset
            .overviewItem ?? null)
        : null
    const visible = [
      ...(list.current?.querySelectorAll<HTMLElement>("[data-overview-item]") ?? []),
    ]
      .map((item) => item.dataset.overviewItem)
      .filter((id): id is string => id !== undefined)
    const to = stepFrom(visible, from, step)
    // Native focus and its roving-tab state must agree before another key
    // can run in this turn (`keysWhileRowsArrive`). Other focus paths may
    // run from lifecycle cleanup and cannot synchronously flush React.
    if (to !== null) flushSync(() => focusItem(to))
  }

  // ⌥ held turns Allow once into Always allow where the review offers it, as ⌥ shows the other choice in a Mac menu.
  const [alt, setAlt] = useState(false)
  useEffect(() => {
    const follow = (event: KeyboardEvent) => setAlt(event.altKey)
    const release = () => setAlt(false)
    window.addEventListener("keydown", follow)
    window.addEventListener("keyup", follow)
    window.addEventListener("blur", release)
    return () => {
      window.removeEventListener("keydown", follow)
      window.removeEventListener("keyup", follow)
      window.removeEventListener("blur", release)
    }
  }, [])

  const settlingOf = useMemo(
    () => new Map(settling.map((entry) => [entry.sessionId, entry])),
    [settling],
  )

  // Wide enough, the peek sits beside the list and follows its choice — a
  // step behind the list, so a key that moves on (an arrow, an answer) draws
  // the list's change in its own frame and the next session's peek after it;
  // where it is not, a chosen row opens its peek beneath it.
  const following = useDeferredValue(current)
  // ⌘R draws the peek of the session it replies to at once, not a step
  // behind, so the pill is there for the next key typed.
  const [replyingTo, setReplyingTo] = useState<string | null>(null)
  const peeked = replyingTo !== null && replyingTo === current ? current : following
  const splitNow = useRef(split)
  splitNow.current = split
  const pick = useCallback(
    (sessionId: string) => {
      choose(sessionId)
      if (!splitNow.current)
        setExpanded((open) => (open === sessionId ? null : sessionId))
    },
    [choose],
  )

  // The session whose reply pill holds the caret, or is to take it: a pill
  // drawn for it takes the caret as it mounts (`ReplyCaret`).
  const caret = useRef<string | null>(null)
  // ⌘R: the keyboard goes to the reply pill of the session it is on — the
  // one on the page, or the one drawn for it now: its peek, beside the list
  // or opened beneath the row, drawn in this same update.
  const reply = (sessionId: string) => {
    caret.current = sessionId
    choose(sessionId)
    setReplyingTo(sessionId)
    setPeekDrawn(true)
    if (!splitNow.current) setExpanded(sessionId)
    section.current
      ?.querySelector<HTMLTextAreaElement>(
        `[data-reply-for="${CSS.escape(sessionId)}"] textarea`,
      )
      ?.focus()
  }
  // Focus landing anywhere but that session's pill lets the caret go: the
  // person moved it (Escape, a click, Tab).
  useEffect(() => {
    const onFocusIn = (event: FocusEvent) => {
      const pill =
        event.target instanceof Element
          ? event.target.closest<HTMLElement>("[data-reply-for]")
          : null
      if (pill?.dataset.replyFor === caret.current) return
      caret.current = null
      setReplyingTo(null)
    }
    document.addEventListener("focusin", onFocusIn)
    return () => document.removeEventListener("focusin", onFocusIn)
  }, [])

  // Escape in a pill: to the list, on the current row, or at its top where
  // it lists none.
  const leaveReply = useCallback(() => focusItem(currentNow.current), [focusItem])

  // Focus the overview loses, it gives back — one rule, whatever lost it: a
  // session changing group (its row drawn anew under another heading) or
  // moving within one (a row reordered as its session streams), the peek
  // beneath a row or beside the list going, a count leaving the line, Show
  // All once nothing is left out. Each takes the focused element off the
  // page, if only to put it back, and focus falls to the page's body, where
  // no key is heard. It goes instead to that element's session's row (a row,
  // or the peek beneath it) — or, the session gone from the list or the
  // element no row's (a count, the peek beside the list, which shows the
  // current session), to the current row, or the list where it lists none —
  // on the frame after the change: a mutation is answered at the microtask
  // after it, whoever made it, and focus lands once the page is laid out.
  //
  // Focus the person moves is theirs. A press anywhere but on the focused
  // element that takes focus from it (a click on text) lets it go as focus
  // leaves, so what follows in the same task does not take it back. Focus
  // lost while the window is away (another app, or tabbed out of the page)
  // is given back when the window has it again. Focus that has landed
  // elsewhere (a reply pill drawn anew takes its caret itself) is left there.
  const lastFocus = useRef<{ element: HTMLElement; sessionId: string | null } | null>(
    null,
  )
  const orderNow = useRef(order)
  orderNow.current = order
  // Every press on the page, counted: one after focus is due back (the click
  // that brings the window back, say) is the person choosing, and wins.
  const presses = useRef(0)
  const giveBack = useRef(() => {})
  giveBack.current = () => {
    const last = lastFocus.current
    const focus = document.activeElement
    if (last === null || (focus !== null && focus !== document.body)) return
    // Away from the window (another app, or tabbed out of the page): due
    // when it comes back, not now.
    if (!document.hasFocus()) return
    lastFocus.current = null
    const { element, sessionId } = last
    const pressed = presses.current
    // On the next frame, once the page is laid out: WebKit scrolls an element
    // focused while its layout is pending into view, `preventScroll` or not.
    // Focus only — the list stays where the person has scrolled it, even as
    // rows reorder under them; walking the list is what brings a row into
    // view. Given only if nothing has taken focus meanwhile, and to the row
    // the list holds then, after every change before the frame.
    requestAnimationFrame(() => {
      const focus = document.activeElement
      if (presses.current !== pressed || (focus !== null && focus !== document.body))
        return
      const listed = sessionId !== null && orderNow.current.includes(sessionId)
      // Moved, not taken away (a row, or a reply pill beneath it, reordered
      // as sessions stream): focus goes back to the element itself, caret
      // and all, so the key typed next lands where the one before did — if
      // it can still take it; a button disabled as it acted cannot.
      if (listed && element.isConnected) {
        element.focus({ preventScroll: true })
        if (document.activeElement === element) return
      }
      const id = listed ? sessionId : currentNow.current
      const column = list.current
      const item =
        id === null
          ? null
          : column?.querySelector<HTMLElement>(`[data-overview-item="${CSS.escape(id)}"]`)
      ;(item ?? column)?.focus({ preventScroll: true })
    })
  }
  useEffect(() => {
    const root = section.current
    if (!root) return
    const sessionOf = (element: HTMLElement) =>
      element
        .closest<HTMLElement>(".agents-row-item")
        ?.querySelector<HTMLElement>("[data-overview-item]")?.dataset.overviewItem ?? null
    const onFocusIn = (event: FocusEvent) => {
      const element = event.target
      lastFocus.current =
        element instanceof HTMLElement && root.contains(element)
          ? { element, sessionId: sessionOf(element) }
          : null
    }
    // A press elsewhere is the person moving focus only if focus moves as
    // part of that press. Focus moves as the default action of `mousedown` —
    // for a mouse, and for the mouse events a touch or a pen sends as it
    // lifts — so the press is taken at `mousedown`, and counts for that task
    // only. A press that leaves focus where it is (the titlebar's drag strip,
    // the edge strip, a scrollbar, a `mousedown` cancelled) changes nothing,
    // and a row taken away while a press is held — Chromium tells it it is
    // losing focus then too — arrives in a later task and is given back.
    // Nothing waits on the release, which a native window drag may swallow.
    let pressing = false
    const onPress = (event: MouseEvent) => {
      presses.current += 1
      const last = lastFocus.current
      pressing =
        last !== null &&
        !(event.target instanceof Node && last.element.contains(event.target))
      if (pressing) window.setTimeout(() => (pressing = false), 0)
    }
    const onFocusOut = (event: FocusEvent) => {
      if (pressing && lastFocus.current?.element === event.target)
        lastFocus.current = null
    }
    const removals = new MutationObserver(() => giveBack.current())
    removals.observe(root, { childList: true, subtree: true })
    const onReturn = () => giveBack.current()
    document.addEventListener("focusin", onFocusIn)
    document.addEventListener("focusout", onFocusOut)
    document.addEventListener("mousedown", onPress, true)
    window.addEventListener("focus", onReturn)
    return () => {
      removals.disconnect()
      document.removeEventListener("focusin", onFocusIn)
      document.removeEventListener("focusout", onFocusOut)
      document.removeEventListener("mousedown", onPress, true)
      window.removeEventListener("focus", onReturn)
    }
  }, [])

  return (
    <ReplyCaret.Provider value={caret}>
      <section
        ref={section}
        className="agents-overview"
        aria-label="Agents"
        data-alt={alt || undefined}
        // Beside nothing, the list is the page's one column, centred: with
        // nothing listed there is no peek to make room for.
        data-split={(split && rowCount > 0) || undefined}
      >
        <div
          ref={surface}
          className="agents-overview-surface"
          data-bare={filled && rowCount > 0 ? undefined : ""}
          data-list-width={listWidth === null ? undefined : true}
          style={
            {
              "--agents-list-min": `${listMin}px`,
              "--agents-peek-min": `${peekMin}px`,
              ...(listWidth === null ? {} : { "--agents-list-width": `${listWidth}px` }),
            } as CSSProperties
          }
        >
          {/* The header stays where it is; only the list under it scrolls. */}
          <div ref={side} className="agents-overview-side">
            <header className="agents-overview-header">
              <PageHeader
                className="agents-overview-title"
                title="Agents"
                actions={
                  drawn > 0 ? (
                    <FilterMenu filter={filter} onChange={setFilter} />
                  ) : undefined
                }
              />
              {drawn > 0 ? (
                <Counts ready={ready} glance={glance} onToggle={toggleGroup} />
              ) : (
                <p className="agents-overview-counts">
                  {chrome
                    ? glanceCounts(glance)
                        .map((count) => count.label)
                        .join(" · ") || quietLine
                    : "\u00a0"}
                </p>
              )}
            </header>
            <div className="agents-overview-scroll">
              <div
                ref={list}
                className="agents-overview-column"
                tabIndex={-1}
                data-overview-listed={
                  ready && (rowCount === 0 || drawn >= rowCount) ? "" : undefined
                }
                onKeyDown={onKeyDown}
              >
                {ready && (rowCount === 0 || drawn > 0) ? (
                  <Groups
                    glance={
                      rowCount === 0 ? glance : listedThrough(glance, drawn, expanded)
                    }
                    current={current}
                    selected={split ? current : null}
                    expanded={split ? null : expanded}
                    settlingOf={settlingOf}
                    onFocusItem={choose}
                    onChoose={pick}
                    onOpen={open}
                    onOpenTerminal={openTerminalItem}
                    onAnswer={answer}
                    onLeaveReply={leaveReply}
                    takesKey={takesKey}
                    onShowAll={() => setFilter(everySession)}
                  />
                ) : (
                  // Until the list is read and its first rows drawn, the page
                  // says it is loading rather than standing blank.
                  <LoadingText className="agents-overview-loading" />
                )}
                <p className="agents-overview-said" aria-live="polite">
                  {said}
                </p>
              </div>
            </div>
            {split && peeked !== null ? (
              <ResizeEdge
                label="Resize Agents List"
                className="agents-overview-edge"
                value={{ now: widths.list, min: listMin, max: listMax(widths.surface) }}
                onStart={() => {
                  dragFrom.current = {
                    list: side.current?.getBoundingClientRect().width ?? widths.list,
                    surface: surface.current?.getBoundingClientRect().width ?? 0,
                  }
                }}
                onMove={(delta) => {
                  const { list: from, surface: room } = dragFrom.current
                  onListWidth(
                    Math.round(Math.min(Math.max(from + delta, listMin), listMax(room))),
                  )
                }}
                onReset={() => onListWidth(null)}
              />
            ) : null}
          </div>
          {split && peekDrawn && peeked !== null ? (
            <aside className="agents-overview-peek" aria-label="Peek">
              <OverviewPeek
                key={peeked}
                itemId={peeked}
                settling={settlingOf.get(peeked)}
                onOpenSession={open}
                onOpenTerminal={openTerminalItem}
                onAnswer={answer}
                onLeaveReply={leaveReply}
              />
            </aside>
          ) : null}
        </div>
      </section>
    </ReplyCaret.Provider>
  )
}

/**
 * The narrowest the list and the peek beside it are drawn: given to the
 * stylesheet (`--agents-list-min`, `--agents-peek-min`), which holds a
 * dragged width between them as the window resizes, and to the edge.
 */
const listMin = 340
const peekMin = 320
const listMax = (surface: number) => Math.max(listMin, surface - peekMin)

/**
 * The first `count` sessions of `glance`, in reading order. Counts stay the
 * full glance's. The footer's "outside this view" waits until the prefix is
 * the whole list, so it does not sit in the middle while later rows arrive.
 */
function listedThrough(
  glance: AgentsGlance,
  count: number,
  kept: string | null,
): AgentsGlance {
  let left = count
  const take = (ids: readonly string[]) => {
    const slice = ids.slice(0, Math.max(0, left))
    left -= slice.length
    // An opened reply keeps its row when it changes group during the opening.
    // The normal prefix still grows one row per frame.
    return kept !== null && ids.includes(kept) && !slice.includes(kept)
      ? ids.filter((id) => id === kept || slice.includes(id))
      : slice
  }
  const needsYou = take(glance.needsYou)
  const working = take(glance.working)
  const finished = take(glance.finished)
  const earlier = take(glance.earlier)
  const complete =
    needsYou.length + working.length + finished.length + earlier.length >=
    glance.needsYou.length +
      glance.working.length +
      glance.finished.length +
      glance.earlier.length
  return {
    ...glance,
    needsYou,
    working,
    finished,
    earlier,
    hidden: complete ? glance.hidden : 0,
  }
}

/** What Show All chooses: every session, at any time, under any tag. */
const everySession: AgentsFilter = { scope: "all", range: "any", tags: [] }

/**
 * The header's counts, each a toggle that shows its group alone — pressed
 * while it does — and, chosen again, every group. Nothing to count, one
 * quiet line; not ready, a line's room held so the header does not move.
 *
 * A count goes from the line when its group has none the filter lets
 * through and is not shown alone — let go at nought, or emptied by the
 * source. When the keyboard was on it, the overview gives it back to the
 * list on the next frame, as it does any focus it loses.
 */
function Counts({
  ready,
  glance,
  onToggle,
}: {
  ready: boolean
  glance: AgentsGlance
  onToggle: (group: AgentsGroup) => void
}) {
  const counts = glanceCounts(glance)
  if (!ready) return <p className="agents-overview-counts">{"\u00a0"}</p>
  if (counts.length === 0) return <p className="agents-overview-counts">{quietLine}</p>
  return (
    // The kit's segmented control, bare: a count shown alone is pressed, none
    // is while every group shows, and choosing the pressed one lets it go.
    <SegmentedControl
      variant="bare"
      className="agents-overview-counts"
      aria-label="Show only"
      value={glance.group ?? ""}
      onValueChange={(value) => {
        const chosen = counts.find((count) => count.group === value)
        if (chosen) onToggle(chosen.group)
      }}
    >
      {counts.map(({ group, label }, index) => (
        <span key={group} className="agents-overview-count">
          {index > 0 ? <span aria-hidden="true">{" · "}</span> : null}
          <SegmentedControlOption value={group} data-group={group}>
            {label}
          </SegmentedControlOption>
        </span>
      ))}
    </SegmentedControl>
  )
}

/** What a group shown alone says when it lists nothing. */
const emptyGroup: Readonly<Record<AgentsGroup, string>> = {
  needsYou: "Nothing needs you",
  working: "Nothing is working",
  finished: "Nothing has finished",
  earlier: "Nothing from earlier",
}

function OverviewPeek({
  itemId,
  settling,
  onOpenSession,
  onOpenTerminal,
  onAnswer,
  onLeaveReply,
}: {
  itemId: string
  settling: Settling | undefined
  onOpenSession: (sessionId: string) => void
  onOpenTerminal: (terminalId: string) => void
  onAnswer: OnAnswer
  onLeaveReply: () => void
}) {
  const isTerminal = useWorkspaceSelector(
    (state) => selectTerminal(state, itemId) !== undefined,
  )
  if (isTerminal) {
    return <TerminalPeek terminalId={itemId} placement="beside" onOpen={onOpenTerminal} />
  }
  return (
    <SessionPeek
      sessionId={itemId}
      placement="beside"
      settling={settling}
      onOpen={onOpenSession}
      onAnswer={onAnswer}
      onLeaveReply={onLeaveReply}
    />
  )
}

function OverviewRow({
  itemId,
  kind,
  current,
  selected,
  expanded,
  settling,
  onFocus,
  onChoose,
  onOpen,
  onOpenTerminal,
  onAnswer,
  onLeaveReply,
  takesKey,
}: {
  itemId: string
  kind: AgentsGroup
  current: boolean
  selected: boolean
  expanded: boolean
  settling: Settling | undefined
  onFocus: (id: string) => void
  onChoose: (id: string) => void
  onOpen: (sessionId: string) => void
  onOpenTerminal: (terminalId: string) => void
  onAnswer: OnAnswer
  onLeaveReply: () => void
  takesKey: (event: KeyboardEvent) => boolean
}) {
  const isTerminal = useWorkspaceSelector(
    (state) => selectTerminal(state, itemId) !== undefined,
  )
  if (isTerminal) {
    return (
      <TerminalOverviewRow
        terminalId={itemId}
        kind={kind}
        current={current}
        selected={selected}
        expanded={expanded}
        onFocus={onFocus}
        onChoose={onChoose}
        onOpen={onOpenTerminal}
        takesKey={takesKey}
      />
    )
  }
  if (kind === "needsYou") {
    return (
      <RequestRow
        sessionId={itemId}
        current={current}
        selected={selected}
        expanded={expanded}
        settling={settling}
        onFocus={onFocus}
        onChoose={onChoose}
        onOpen={onOpen}
        onAnswer={onAnswer}
        onLeaveReply={onLeaveReply}
        takesKey={takesKey}
      />
    )
  }
  return (
    <SessionRow
      sessionId={itemId}
      kind={kind}
      current={current}
      selected={selected}
      expanded={expanded}
      onFocus={onFocus}
      onChoose={onChoose}
      onOpen={onOpen}
      onAnswer={onAnswer}
      onLeaveReply={onLeaveReply}
    />
  )
}

function Groups({
  glance,
  current,
  selected,
  expanded,
  settlingOf,
  onFocusItem,
  onChoose,
  onOpen,
  onOpenTerminal,
  onAnswer,
  onLeaveReply,
  takesKey,
  onShowAll,
}: {
  glance: AgentsGlance
  current: string | null
  selected: string | null
  expanded: string | null
  settlingOf: ReadonlyMap<string, Settling>
  onFocusItem: (id: string) => void
  onChoose: (id: string) => void
  onOpen: (sessionId: string) => void
  onOpenTerminal: (terminalId: string) => void
  onAnswer: OnAnswer
  onLeaveReply: () => void
  takesKey: (event: KeyboardEvent) => boolean
  /** Widens the filter to every session, which lists all it kept out. */
  onShowAll: () => void
}) {
  const row = (itemId: string) => ({
    itemId,
    current: itemId === current,
    selected: itemId === selected,
    expanded: itemId === expanded,
    settling: settlingOf.get(itemId),
    onFocus: onFocusItem,
    onChoose,
    onOpen,
    onOpenTerminal,
    onAnswer,
    onLeaveReply,
    takesKey,
  })
  // Nothing listed at all, or nothing of the group shown alone: one quiet
  // line, never an empty page (`quietOf`).
  const quiet = quietOf(glance)
  return (
    <>
      {quiet === "all" ? (
        <AllClear />
      ) : quiet !== null ? (
        <EmptyState
          variant="compact"
          className="agents-overview-resting"
          title={emptyGroup[quiet]}
        />
      ) : null}
      {/* Shown only while something waits: an empty section is nothing to review. */}
      {glance.needsYou.length > 0 ? (
        <section className="agents-overview-group" aria-labelledby="agents-needs-you">
          <h2 id="agents-needs-you">
            {/* The page's one warm point: what waits on the person. */}
            <StatusGlyph status="needs-you" flush decorative />
            Needs you
          </h2>
          <ul role="list" className="agents-overview-list">
            {glance.needsYou.map((id) => (
              <OverviewRow key={id} {...row(id)} kind="needsYou" />
            ))}
          </ul>
        </section>
      ) : null}
      {glance.working.length > 0 ? (
        <section className="agents-overview-group" aria-labelledby="agents-working">
          <h2 id="agents-working">Working</h2>
          <ul role="list" className="agents-overview-list">
            {glance.working.map((id) => (
              <OverviewRow key={id} {...row(id)} kind="working" />
            ))}
          </ul>
        </section>
      ) : null}
      {glance.finished.length > 0 ? (
        <section className="agents-overview-group" aria-labelledby="agents-finished">
          <h2 id="agents-finished">Finished</h2>
          <ul role="list" className="agents-overview-list">
            {glance.finished.map((id) => (
              <OverviewRow key={id} {...row(id)} kind="finished" />
            ))}
          </ul>
        </section>
      ) : null}
      {glance.earlier.length > 0 ? (
        <section className="agents-overview-group" aria-labelledby="agents-earlier">
          <h2 id="agents-earlier">Earlier</h2>
          <ul role="list" className="agents-overview-list">
            {glance.earlier.map((id) => (
              <OverviewRow key={id} {...row(id)} kind="earlier" />
            ))}
          </ul>
        </section>
      ) : null}
      {glance.hidden > 0 ? (
        <p className="agents-overview-footnote">
          {glance.hidden} more {glance.hidden === 1 ? "session" : "sessions"} outside this
          view
          {" · "}
          <button type="button" onClick={onShowAll}>
            Show All
          </button>
        </p>
      ) : null}
    </>
  )
}

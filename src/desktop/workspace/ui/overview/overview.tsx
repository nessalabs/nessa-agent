import {
  useCallback,
  useDeferredValue,
  useEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent as ReactKeyboardEvent,
  type RefObject,
} from "react"
import { DesktopIcon } from "../../../ui/icons"
import { EmptyState } from "@nessa-ui/react/empty-state"
import { LoadingText } from "@nessa-ui/react/loading-text"
import { PageHeader } from "@nessa-ui/react/page-header"
import { VirtualStack } from "@nessa-ui/react/virtual-stack"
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
  agentsGroups,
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

const heldAtMost = 2000

const identity = (id: string) => id
const alwaysHoldEnd = () => true

const steps: Partial<Record<string, Step>> = {
  next: "next",
  previous: "previous",
  first: "first",
  last: "last",
}

export default function AgentsOverview({
  split,
  listWidth,
  onListWidth,
  onLeave,
}: {
  split: boolean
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
  const minute = Math.floor(now / 60_000) * 60_000
  const glance = useWorkspaceSelector(
    (state) => selectGlance(state, held, minute),
    sameGlance,
  )
  const order = useMemo(() => readingOrder(glance), [glance])
  const [filled, setFilled] = useState(false)
  useEffect(() => {
    if (filled) return
    const frame = requestAnimationFrame(() => {
      flushSync(() => setFilled(true))
    })
    return () => cancelAnimationFrame(frame)
  }, [filled])
  const rowCount = order.length
  const [peekDrawn, setPeekDrawn] = useState(false)
  useEffect(() => {
    if (!filled || peekDrawn) return
    const frame = requestAnimationFrame(() => {
      flushSync(() => setPeekDrawn(true))
    })
    return () => cancelAnimationFrame(frame)
  }, [filled, peekDrawn])
  const current = selected !== null && order.includes(selected) ? selected : null
  const choose = useCallback(
    (sessionId: string) => dispatch(selectInOverview({ sessionId })),
    [dispatch],
  )
  const setFilter = useCallback(
    (next: AgentsFilter) => dispatch(filterOverview({ filter: next })),
    [dispatch],
  )
  const toggleGroup = useCallback(
    (chosen: AgentsGroup) =>
      dispatch(showOverviewGroup({ group: chosen === group ? null : chosen })),
    [dispatch, group],
  )
  const [expanded, setExpanded] = useState<string | null>(null)
  const scrollRef = useRef<HTMLDivElement>(null)
  const list = useRef<HTMLDivElement>(null)
  const pendingFocus = useRef<{ readonly id: string; readonly scroll: boolean } | null>(
    null,
  )

  const section = useRef<HTMLElement>(null)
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
  const scrollFrame = useRef(0)
  useEffect(
    () => () => {
      if (scrollFrame.current) cancelAnimationFrame(scrollFrame.current)
    },
    [],
  )
  const focusItem = useCallback(
    (id: string | null, scroll = true) => {
      const column = list.current
      if (!column) return
      if (id === null) {
        pendingFocus.current = null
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
      if (!item) {
        pendingFocus.current = { id, scroll }
        choose(id)
        return
      }
      pendingFocus.current = null
      item.focus({ preventScroll: true })
      if (!scroll) return
      if (scrollFrame.current) cancelAnimationFrame(scrollFrame.current)
      scrollFrame.current = requestAnimationFrame(() => {
        scrollFrame.current = 0
        if (!item.isConnected) return
        item.scrollIntoView({
          block: "nearest",
          behavior: reducedMotion() ? "auto" : "smooth",
        })
      })
    },
    [choose],
  )

  useEffect(() => {
    const wanted = pendingFocus.current
    if (!wanted) return
    if (!order.includes(wanted.id)) {
      pendingFocus.current = null
      return
    }
    const item = list.current?.querySelector<HTMLElement>(
      `[data-overview-item="${CSS.escape(wanted.id)}"]`,
    )
    if (!item) return
    pendingFocus.current = null
    item.focus({ preventScroll: true })
    if (wanted.scroll) {
      item.scrollIntoView?.({
        block: "nearest",
        behavior: reducedMotion() ? "auto" : "smooth",
      })
    }
  }, [current, order])

  const currentNow = useRef(current)
  currentNow.current = current

  const landed = useRef<"none" | "column" | "item">("none")
  const cancelLand = useRef<(() => void) | null>(null)
  useEffect(() => () => cancelLand.current?.(), [])
  useEffect(() => {
    if (landed.current === "item" || cancelLand.current !== null || !ready) return
    if (filled && !peekDrawn) return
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
  }, [ready, filled, peekDrawn, current, focusItem])

  const timers = useRef(new Set<number>())
  const watches = useRef(new Set<() => void>())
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
        if (outcome !== "sent") {
          release()
          return
        }
        phase("leaving")
        setSaid(`${answeredLabels[choice]}: ${summary.title}`)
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
    const from =
      event.target instanceof HTMLElement
        ? (event.target.closest<HTMLElement>("[data-overview-item]")?.dataset
            .overviewItem ?? null)
        : null
    const to = stepFrom(order, from, step)
    if (to !== null) flushSync(() => focusItem(to))
  }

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

  const following = useDeferredValue(current)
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

  const caret = useRef<string | null>(null)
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

  const leaveReply = useCallback(() => focusItem(currentNow.current), [focusItem])

  const lastFocus = useRef<{ element: HTMLElement; sessionId: string | null } | null>(
    null,
  )
  const orderNow = useRef(order)
  orderNow.current = order
  const presses = useRef(0)
  const giveBackFrame = useRef(0)
  const giveBack = useRef(() => {})
  giveBack.current = () => {
    const last = lastFocus.current
    const focus = document.activeElement
    if (last === null || (focus !== null && focus !== document.body)) return
    if (!document.hasFocus()) return
    lastFocus.current = null
    const { element, sessionId } = last
    const pressed = presses.current
    if (giveBackFrame.current) cancelAnimationFrame(giveBackFrame.current)
    giveBackFrame.current = requestAnimationFrame(() => {
      giveBackFrame.current = 0
      const focus = document.activeElement
      if (presses.current !== pressed || (focus !== null && focus !== document.body))
        return
      const listed = sessionId !== null && orderNow.current.includes(sessionId)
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
    let pressing = false
    let pressTimer = 0
    const onPress = (event: MouseEvent) => {
      presses.current += 1
      const last = lastFocus.current
      pressing =
        last !== null &&
        !(event.target instanceof Node && last.element.contains(event.target))
      if (pressTimer) window.clearTimeout(pressTimer)
      if (pressing)
        pressTimer = window.setTimeout(() => {
          pressTimer = 0
          pressing = false
        }, 0)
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
      if (giveBackFrame.current) {
        cancelAnimationFrame(giveBackFrame.current)
        giveBackFrame.current = 0
      }
      if (pressTimer) window.clearTimeout(pressTimer)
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
          <div ref={side} className="agents-overview-side">
            <header className="agents-overview-header">
              <PageHeader
                className="agents-overview-title"
                title="Agents"
                actions={
                  filled && rowCount > 0 ? (
                    <FilterMenu filter={filter} onChange={setFilter} />
                  ) : undefined
                }
              />
            </header>
            <div ref={scrollRef} className="agents-overview-scroll">
              <div
                ref={list}
                className="agents-overview-column"
                tabIndex={-1}
                data-overview-listed={
                  ready && (rowCount === 0 || filled) ? "" : undefined
                }
                onKeyDown={onKeyDown}
              >
                {ready && (rowCount === 0 || filled) ? (
                  <Groups
                    glance={glance}
                    scrollRef={scrollRef}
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
                    onToggleGroup={toggleGroup}
                  />
                ) : (
                  <LoadingText className="agents-overview-loading" />
                )}
                <p className="agents-overview-said" aria-live="polite">
                  {said}
                </p>
              </div>
            </div>
            {split && peeked !== null ? (
              <ResizeEdge
                label="Resize agents list"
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

const listMin = 340
const peekMin = 320
const listMax = (surface: number) => Math.max(listMin, surface - peekMin)

const everySession: AgentsFilter = { scope: "all", range: "any", tags: [] }

function GroupHeading({
  group,
  glance,
  onToggle,
}: {
  group: AgentsGroup
  glance: AgentsGlance
  onToggle: (group: AgentsGroup) => void
}) {
  const alone = glance.group === group
  const count = glance.counts[group]
  return (
    <h2 id={headingIds[group]}>
      <button
        type="button"
        className="agents-overview-heading"
        data-group={group}
        aria-pressed={alone}
        onClick={() => onToggle(group)}
      >
        {group === "needsYou" ? <DesktopIcon name="needsYou" /> : null}
        {groupNames[group]}
        {count > 0 || alone ? (
          <span className="agents-overview-heading-count">{count}</span>
        ) : null}
      </button>
    </h2>
  )
}

const groupNames: Readonly<Record<AgentsGroup, string>> = {
  needsYou: "Needs you",
  working: "Working",
  finished: "Finished",
  earlier: "Earlier",
}

const headingIds: Readonly<Record<AgentsGroup, string>> = {
  needsYou: "agents-needs-you",
  working: "agents-working",
  finished: "agents-finished",
  earlier: "agents-earlier",
}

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
  first,
  last,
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
  first: boolean
  last: boolean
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
        first={first}
        last={last}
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
        first={first}
        last={last}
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
      first={first}
      last={last}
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
  scrollRef,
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
  onToggleGroup,
}: {
  glance: AgentsGlance
  scrollRef: RefObject<HTMLElement | null>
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
  onShowAll: () => void
  onToggleGroup: (group: AgentsGroup) => void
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
  const quiet = quietOf(glance)
  const keptByGroup = useMemo(() => {
    const map = new Map<AgentsGroup, readonly string[]>()
    for (const group of agentsGroups) {
      const ids = glance[group]
      const kept: string[] = []
      if (current !== null && ids.includes(current)) kept.push(current)
      if (expanded !== null && expanded !== current && ids.includes(expanded))
        kept.push(expanded)
      if (kept.length > 0) map.set(group, kept)
    }
    return map
  }, [glance, current, expanded])
  return (
    <>
      {quiet === "all" ? (
        <AllClear />
      ) : quiet !== null ? (
        <section className="agents-overview-group" aria-labelledby={headingIds[quiet]}>
          <GroupHeading group={quiet} glance={glance} onToggle={onToggleGroup} />
          <EmptyState
            variant="compact"
            className="agents-overview-resting"
            title={emptyGroup[quiet]}
          />
        </section>
      ) : null}
      {agentsGroups.map((group) => {
        const ids = glance[group]
        if (ids.length === 0) return null
        const kept = keptByGroup.get(group)
        return (
          <section
            key={group}
            className="agents-overview-group"
            aria-labelledby={headingIds[group]}
          >
            <GroupHeading group={group} glance={glance} onToggle={onToggleGroup} />
            <div role="list" className="agents-overview-list">
              <VirtualStack
                items={ids}
                getKey={identity}
                scrollRef={scrollRef}
                estimate={group === "needsYou" ? 116 : 64}
                overscan={500}
                holdEnd={alwaysHoldEnd}
                keep={kept}
                rowClassName="agents-overview-virtual-row"
              >
                {(id, index) => (
                  <OverviewRow
                    {...row(id)}
                    kind={group}
                    first={index === 0}
                    last={index === ids.length - 1}
                  />
                )}
              </VirtualStack>
            </div>
          </section>
        )
      })}
      {glance.hidden > 0 ? (
        <p className="agents-overview-footnote">
          {glance.hidden} more {glance.hidden === 1 ? "chat" : "chats"} outside this view
          {" · "}
          <button type="button" onClick={onShowAll}>
            Show all
          </button>
        </p>
      ) : null}
    </>
  )
}

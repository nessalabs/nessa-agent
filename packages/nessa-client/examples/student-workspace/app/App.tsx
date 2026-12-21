import * as React from "react"
import { Button } from "@nessa-ui/react/button"
import {
  EventCalendar,
  EventCalendarGrid,
  EventCalendarToolbar,
  type EventCalendarEvent,
} from "@nessa-ui/react/event-calendar"
import {
  ArrowLeft,
  ArrowRight,
  BookOpen,
  Check,
  ChevronLeft,
  ChevronRight,
  Clock3,
  CornerDownLeft,
  FilePen,
  Link2,
  NotebookPen,
  Pause,
  Plus,
  Presentation,
  type LucideIcon,
  Timer,
  X,
} from "lucide-react"

import {
  addDaysIsoDate,
  answerQuizAndUpdateWeakSpots,
  createSampleWeakSpots,
  DEFAULT_QUIZ_QUESTIONS,
  isFixedTimeEvent,
  isPlannedPastDue,
  markMastered,
  moveDoDate,
  recordWeakSpot,
  splitBrainDump,
  startActiveRecall,
  toggleItemCompleted,
  type ActiveRecallState,
  type Course,
  type CourseId,
  type QuizQuestion,
  type WeakSpot,
  localIsoDate,
  type WorkspaceItem,
} from "../workspace"
import {
  focusOnGone,
  IDLE_FOCUS,
  pressTimer,
  remainingMs,
  settleFocus,
  type FocusSession,
} from "./focus"
import { SubjectIcon } from "./subject"
import { askForHelp, saveStudySheet, type HostBridge } from "./host"
import {
  calendarItems,
  countdowns,
  courseById,
  courseName,
  shortCode,
  COURSES,
  courseSummary,
  dueNote,
  dueTime,
  groupByDay,
  heroSentence,
  longDate,
  lookFor,
  minutesLabel,
  parseIso,
  nextLecture,
  relativeDay,
  resourcesFor,
  sampleItems,
  sheetSave,
  studySheet,
  timeLabel,
  timeRange,
  todayProgress,
  upNext,
  weekdayName,
  type Resource,
  type SheetSave,
} from "./model"

type View =
  | { readonly name: "today" }
  | { readonly name: "week" }
  | { readonly name: "study"; readonly courseId: CourseId | null }
  | { readonly name: "course"; readonly id: CourseId }

interface Toast {
  readonly id: number
  readonly text: string
  readonly undo?: () => void
}

const HUE_CLASSES = COURSES.map(
  (course) => `.sw-hue-${course.id}{--hue:${lookFor(course.id).hue}}`,
).join("")

function hueStyle(courseId: CourseId): React.CSSProperties {
  return { "--hue": lookFor(courseId).hue } as React.CSSProperties
}

function isTyping(target: EventTarget | null): boolean {
  return (
    target instanceof HTMLElement &&
    (/^(INPUT|TEXTAREA|SELECT)$/.test(target.tagName) || target.isContentEditable)
  )
}

function capitalise(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1)
}

export function App({ clock, host }: { clock: () => number; host?: HostBridge }) {
  return (
    <ClockContext.Provider value={clock}>
      <HostContext.Provider value={host}>
        <Workspace />
      </HostContext.Provider>
    </ClockContext.Provider>
  )
}

const HostContext = React.createContext<HostBridge | undefined>(undefined)

function useHostProject(host: HostBridge | undefined): string | undefined {
  const [project, setProject] = React.useState(() => host?.project())
  React.useEffect(() => {
    if (!host) return
    setProject(host.project())
    return host.onProject(setProject)
  }, [host])
  return project
}

function GetHelp({ course }: { course: Course }) {
  const host = React.useContext(HostContext)
  const project = useHostProject(host)
  const [asked, setAsked] = React.useState<"idle" | "asking" | "asked" | "refused">(
    "idle",
  )
  if (!host || project === undefined) return null
  const ask = () => {
    setAsked("asking")
    askForHelp(host, `Help with ${courseName(course)}`).then(
      () => setAsked("asked"),
      () => setAsked("refused"),
    )
  }
  return (
    <section>
      <h2 className="sw-side-title">Stuck?</h2>
      <button
        type="button"
        className="sw-practice"
        disabled={asked === "asking"}
        onClick={ask}
      >
        <span>{asked === "asking" ? "Asking for help…" : "Get help"}</span>
        <ArrowRight size={14} strokeWidth={1.75} aria-hidden />
      </button>
      {asked === "asked" && (
        <p className="sw-empty" role="status">
          An agent is on it. You’ll find it in Issues.
        </p>
      )}
      {asked === "refused" && (
        <p className="sw-empty" role="alert">
          Couldn’t ask for help. Try again.
        </p>
      )}
    </section>
  )
}

function SaveStudySheet({
  course,
  weakSpots,
}: {
  course: Course
  weakSpots: readonly WeakSpot[]
}) {
  const host = React.useContext(HostContext)
  const project = useHostProject(host)
  const clock = useClock()
  const [saved, setSaved] = React.useState<"idle" | "saving" | "saved" | "refused">(
    "idle",
  )
  const failed = React.useRef<SheetSave | undefined>(undefined)
  if (!host || project === undefined) return null
  const save = () => {
    setSaved("saving")
    const attempt = sheetSave(failed.current, () => ({
      requestId: `study-sheet-${course.id}-${clock()}`,
      sheet: studySheet(course, weakSpots),
    }))
    failed.current = attempt
    saveStudySheet(host, attempt.sheet, attempt.requestId).then(
      () => {
        failed.current = undefined
        setSaved("saved")
      },
      () => setSaved("refused"),
    )
  }
  return (
    <section>
      <button
        type="button"
        className="sw-practice"
        disabled={saved === "saving"}
        onClick={save}
      >
        <span>{saved === "saving" ? "Saving…" : "Save as study sheet"}</span>
        <ArrowRight size={14} strokeWidth={1.75} aria-hidden />
      </button>
      {saved === "saved" && (
        <p className="sw-empty" role="status">
          Saved. You’ll find it in this app’s project.
        </p>
      )}
      {saved === "refused" && (
        <p className="sw-empty" role="alert">
          Couldn’t save the study sheet. Try again.
        </p>
      )}
    </section>
  )
}

const ClockContext = React.createContext<() => number>(() => 0)

function useClock(): () => number {
  return React.useContext(ClockContext)
}

const TodayContext = React.createContext("")

function useToday(): string {
  return React.useContext(TodayContext)
}

function useTodayFrom(clock: () => number): string {
  const [today, setToday] = React.useState(() => localIsoDate(clock()))
  React.useEffect(() => {
    const timer = window.setInterval(() => setToday(localIsoDate(clock())), 60_000)
    return () => window.clearInterval(timer)
  }, [clock])
  return today
}

function Workspace() {
  const clock = useClock()
  const TODAY = useTodayFrom(clock)
  const [items, setItems] = React.useState<readonly WorkspaceItem[]>(() =>
    sampleItems(TODAY),
  )
  const [weakSpots, setWeakSpots] = React.useState<readonly WeakSpot[]>(() =>
    createSampleWeakSpots(clock()),
  )
  const [view, setView] = React.useState<View>({ name: "today" })
  const [toast, setToast] = React.useState<Toast | null>(null)
  const mainRef = React.useRef<HTMLElement>(null)

  React.useEffect(() => {
    if (!toast) return
    const timer = window.setTimeout(() => setToast(null), 4200)
    return () => window.clearTimeout(timer)
  }, [toast])

  React.useEffect(() => {
    mainRef.current?.scrollTo({ top: 0 })
  }, [view])

  const say = React.useCallback(
    (text: string, undo?: () => void) => {
      setToast({ id: clock(), text, undo })
    },
    [clock],
  )

  const toggleDone = React.useCallback(
    (id: string) => {
      const item = items.find((entry) => entry.id === id)
      setItems((current) => toggleItemCompleted(current, id))
      if (item && !item.completed)
        say("Done", () =>
          setItems((current) =>
            current.map((entry) =>
              entry.id === id ? { ...entry, completed: false } : entry,
            ),
          ),
        )
    },
    [items, say],
  )

  const moveTo = React.useCallback(
    (id: string, day: string) => {
      const result = moveDoDate(items, id, day)
      if (!result.ok) {
        if (result.reason === "fixed_time_event") {
          say(
            result.kind === "exam"
              ? "Exams have a fixed time."
              : "Shifts have a fixed time.",
          )
        }
        return
      }
      const previous = items.find((entry) => entry.id === id)?.plannedFor
      setItems(result.items)
      say(`Moved to ${relativeDay(day, TODAY)}`, () =>
        setItems((current) => {
          if (previous === undefined) return current
          const undone = moveDoDate(current, id, previous)
          return undone.ok ? undone.items : current
        }),
      )
    },
    [items, say, TODAY],
  )

  const tabs = [
    { name: "today", label: "Today" },
    { name: "week", label: "Week" },
    { name: "study", label: "Study" },
  ] as const

  const rowActions = { onToggle: toggleDone, onMove: moveTo }
  const focusItem = upNext(items, TODAY)

  return (
    <TodayContext.Provider value={TODAY}>
      <div className="sw-app">
        <style>{HUE_CLASSES}</style>
        <header className="sw-top">
          {view.name === "course" ? (
            <button
              type="button"
              className="sw-back"
              onClick={() => setView({ name: "today" })}
            >
              <ArrowLeft size={15} strokeWidth={1.75} aria-hidden />
              Today
            </button>
          ) : (
            <nav className="sw-tabs" aria-label="Views">
              {tabs.map((tab) => (
                <button
                  key={tab.name}
                  type="button"
                  className="sw-tab"
                  aria-current={view.name === tab.name ? "page" : undefined}
                  onClick={() =>
                    setView(
                      tab.name === "study"
                        ? { name: "study", courseId: null }
                        : tab.name === "week"
                          ? { name: "week" }
                          : { name: "today" },
                    )
                  }
                >
                  {tab.label}
                </button>
              ))}
            </nav>
          )}
        </header>

        <main className="sw-main" ref={mainRef}>
          {view.name === "today" && (
            <TodayView
              items={items}
              {...rowActions}
              onCourse={(id) => setView({ name: "course", id })}
            />
          )}
          {view.name === "week" && <WeekView items={items} onMove={moveTo} />}
          {view.name === "study" && (
            <StudyView
              key={view.courseId ?? "all"}
              courseId={view.courseId}
              weakSpots={weakSpots}
              onWeakSpots={setWeakSpots}
              onCourse={(courseId) => setView({ name: "study", courseId })}
            />
          )}
          {view.name === "course" && (
            <CourseView
              course={courseById(view.id)}
              items={items}
              weakSpots={weakSpots}
              {...rowActions}
              onStudy={() => setView({ name: "study", courseId: view.id })}
            />
          )}
        </main>

        <Dock
          items={items}
          next={focusItem}
          onDone={toggleDone}
          onAdd={(added) => {
            setItems([...items, ...added])
            say(added.length === 1 ? "Added" : `Added ${added.length}`)
          }}
        />

        {toast && (
          <div className="sw-toast" role="status" key={toast.id}>
            <span>{toast.text}</span>
            {toast.undo && (
              <button
                type="button"
                onClick={() => {
                  toast.undo?.()
                  setToast(null)
                }}
              >
                Undo
              </button>
            )}
          </div>
        )}
      </div>
    </TodayContext.Provider>
  )
}

interface RowActions {
  onToggle: (id: string) => void
  onMove: (id: string, day: string) => void
}

function TodayView(
  props: RowActions & {
    items: readonly WorkspaceItem[]
    onCourse: (id: CourseId) => void
  },
) {
  const TODAY = useToday()
  const { items } = props
  const [showDone, setShowDone] = React.useState(false)
  const groups = groupByDay(items, TODAY)
  const done = items.filter((item) => item.completed)
  const progress = todayProgress(items, TODAY)
  const soon = countdowns(items, TODAY).slice(0, 4)
  return (
    <div className="sw-page">
      <section className="sw-hero">
        <p className="sw-eyebrow">{weekdayName(TODAY)}</p>
        <h1 className="sw-date">{longDate(TODAY)}</h1>
        <p className="sw-lede">{heroSentence(items, TODAY)}</p>
        {progress.total > 0 && (
          <div
            className="sw-progress"
            aria-label={`${progress.done} of ${progress.total} done today`}
          >
            <span className="sw-progress-track">
              <span
                className="sw-progress-fill"
                style={{ transform: `scaleX(${progress.done / progress.total})` }}
              />
            </span>
            <span className="sw-progress-text">
              {progress.done} of {progress.total} done
            </span>
          </div>
        )}
      </section>

      <div className="sw-grid">
        <div className="sw-days">
          {groups.map((group) => {
            const rows = group.items
            return (
              <section key={group.key} className="sw-day">
                <h2 className="sw-day-title">
                  {group.title}
                  {group.note && <span>{group.note}</span>}
                </h2>
                {rows.length === 0 ? (
                  <p className="sw-empty">
                    {group.key === TODAY
                      ? "That's everything for today."
                      : "Nothing planned."}
                  </p>
                ) : (
                  <ul className="sw-list">
                    {rows.map((item) => (
                      <TaskRow key={item.id} item={item} showCourse {...props} />
                    ))}
                  </ul>
                )}
              </section>
            )
          })}
          {done.length > 0 && (
            <section className="sw-day">
              <button
                type="button"
                className="sw-done-toggle"
                onClick={() => setShowDone(!showDone)}
              >
                {showDone ? "Hide done" : `Done (${done.length})`}
              </button>
              {showDone && (
                <ul className="sw-list">
                  {done.map((item) => (
                    <TaskRow key={item.id} item={item} showCourse {...props} />
                  ))}
                </ul>
              )}
            </section>
          )}
        </div>

        <aside className="sw-side">
          {soon.length > 0 && (
            <section>
              <h2 className="sw-side-title">Coming up</h2>
              <ul className="sw-soon">
                {soon.map((entry) => (
                  <li key={entry.id} style={hueStyle(entry.courseId)}>
                    <span className="sw-soon-days">
                      {entry.days === 0
                        ? "Today"
                        : entry.days === 1
                          ? "1 day"
                          : `${entry.days} days`}
                    </span>
                    <span className="sw-soon-what">
                      <span className="sw-soon-label">{entry.label}</span>
                      <span className="sw-soon-meta">
                        <SubjectIcon course={courseById(entry.courseId)} />
                        {entry.code} · {entry.when}
                      </span>
                    </span>
                  </li>
                ))}
              </ul>
            </section>
          )}
          <section>
            <h2 className="sw-side-title">Courses</h2>
            <ul className="sw-course-rows">
              {COURSES.map((course) => (
                <CourseRow
                  key={course.id}
                  course={course}
                  items={items}
                  onOpen={() => props.onCourse(course.id)}
                />
              ))}
            </ul>
          </section>
        </aside>
      </div>
    </div>
  )
}

function Dock({
  items,
  next,
  onDone,
  onAdd,
}: {
  items: readonly WorkspaceItem[]
  next: WorkspaceItem | null
  onDone: (id: string) => void
  onAdd: (items: readonly WorkspaceItem[]) => void
}) {
  const TODAY = useToday()
  const clock = useClock()
  const [text, setText] = React.useState("")
  const [tucked, setTucked] = React.useState(false)
  const [session, setSession] = React.useState<FocusSession>(IDLE_FOCUS)
  const [, setTick] = React.useState(0)
  const inputRef = React.useRef<HTMLInputElement>(null)
  const parsed = React.useMemo(
    () => (text.trim() ? splitBrainDump(text, { defaultPlannedFor: TODAY }) : []),
    [text, TODAY],
  )

  const sessionItem =
    session.phase === "idle"
      ? null
      : (items.find((entry) => entry.id === session.itemId && !entry.completed) ?? null)
  const liveIds = React.useMemo(
    () => new Set(items.filter((entry) => !entry.completed).map((entry) => entry.id)),
    [items],
  )
  const kept = focusOnGone(session, liveIds)
  if (kept !== session) setSession(kept)
  const item = sessionItem ?? next
  const now = clock()
  const left = Math.ceil(remainingMs(session, now) / 1000)

  React.useEffect(() => {
    if (session.phase !== "running") return
    const timer = window.setInterval(() => {
      const settled = settleFocus(session, clock())
      if (settled !== session) setSession(settled)
      else setTick((value) => value + 1)
    }, 250)
    return () => window.clearInterval(timer)
  }, [session, clock])

  React.useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (isTyping(event.target)) return
      if (event.key === "n" && !event.metaKey && !event.ctrlKey && !event.altKey) {
        event.preventDefault()
        setTucked(false)
        window.requestAnimationFrame(() => inputRef.current?.focus())
      }
    }
    window.addEventListener("keydown", onKey)
    return () => window.removeEventListener("keydown", onKey)
  }, [])

  const toggleTimer = () => {
    if (item) setSession(pressTimer(session, item.id, clock()))
  }

  const submit = () => {
    if (parsed.length === 0) return
    const stamp = clock()
    onAdd(
      parsed.map((entry, index) => ({
        id: `item-added-${stamp}-${index}`,
        title: entry.title,
        courseId: entry.courseId,
        kind: entry.kind,
        dueAt: entry.dueAt,
        plannedFor: entry.plannedFor,
        completed: false,
      })),
    )
    setText("")
  }

  const running = session.phase === "running"
  const started = session.phase !== "idle"
  const time = `${Math.floor(left / 60)}:${String(left % 60).padStart(2, "0")}`

  if (tucked) {
    return (
      <button
        type="button"
        className="sw-dock-tab"
        aria-label={started ? `Show the bar, ${time} left` : "Show the add and focus bar"}
        onClick={() => setTucked(false)}
      >
        <ChevronLeft size={14} strokeWidth={2} aria-hidden />
        {started ? (
          <span className="sw-focus-time" data-running={running || undefined}>
            {time}
          </span>
        ) : (
          <Plus size={15} strokeWidth={2} aria-hidden />
        )}
      </button>
    )
  }

  return (
    <section className="sw-dock" aria-label="Add and focus">
      {parsed.length > 0 && (
        <ul className="sw-capture-preview">
          {parsed.map((entry, index) => (
            <li key={`${entry.title}-${index}`} style={hueStyle(entry.courseId)}>
              <SubjectIcon course={courseById(entry.courseId)} />
              <span className="sw-capture-code">{shortCode(entry.courseId)}</span>
              <span className="sw-capture-title">{entry.title}</span>
            </li>
          ))}
        </ul>
      )}
      {sessionItem && (
        <div className="sw-dock-focus" style={hueStyle(sessionItem.courseId)}>
          <SubjectIcon course={courseById(sessionItem.courseId)} size={14} />
          <span className="sw-focus-label">
            {session.phase === "finished" ? "Time for a break" : "Focusing on"}
          </span>
          <span className="sw-focus-title">{sessionItem.title}</span>
          <button
            type="button"
            className="sw-dock-link"
            onClick={() => {
              setSession(IDLE_FOCUS)
              onDone(sessionItem.id)
            }}
          >
            <Check size={13} strokeWidth={2.25} aria-hidden />
            Done
          </button>
        </div>
      )}
      <div className="sw-dock-row">
        <Plus size={16} strokeWidth={1.75} className="sw-dock-plus" aria-hidden />
        <input
          ref={inputRef}
          className="sw-capture-input"
          value={text}
          placeholder="Add something… “CS 220 pset 6, email Dr. Patel”"
          aria-label="Add to today"
          onChange={(event) => setText(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter" && !event.nativeEvent.isComposing) {
              event.preventDefault()
              submit()
            } else if (event.key === "Escape") {
              if (text) setText("")
              else inputRef.current?.blur()
            }
          }}
        />
        {parsed.length > 0 ? (
          <button
            type="button"
            className="sw-focus-btn sw-focus-main"
            aria-label="Add"
            onClick={submit}
          >
            <CornerDownLeft size={14} strokeWidth={2} aria-hidden />
          </button>
        ) : (
          <kbd className="sw-kbd">N</kbd>
        )}
        <span className="sw-dock-sep" aria-hidden />
        {item && (
          <button
            type="button"
            className="sw-focus-btn sw-dock-timer"
            data-running={running || undefined}
            data-started={started || undefined}
            aria-label={
              running
                ? `Pause focus, ${time} left`
                : session.phase === "paused"
                  ? `Resume focus, ${time} left`
                  : `Focus 25 minutes on ${item.title}`
            }
            title={
              running
                ? "Pause"
                : session.phase === "paused"
                  ? "Resume"
                  : `Focus 25 min on ${item.title}`
            }
            onClick={toggleTimer}
          >
            {running ? (
              <Pause size={14} strokeWidth={2} aria-hidden />
            ) : (
              <Timer size={16} strokeWidth={1.75} aria-hidden />
            )}
            {started && <span className="sw-focus-time">{time}</span>}
          </button>
        )}
        <button
          type="button"
          className="sw-focus-btn"
          aria-label="Tuck to the side"
          onClick={() => setTucked(true)}
        >
          <ChevronRight size={14} strokeWidth={2} aria-hidden />
        </button>
      </div>
    </section>
  )
}

function TaskRow({
  item,
  showCourse,
  onToggle,
  onMove,
}: RowActions & { item: WorkspaceItem; showCourse: boolean }) {
  const TODAY = useToday()
  const [open, setOpen] = React.useState(false)
  const fixed = isFixedTimeEvent(item.kind)
  const note = dueNote(item, TODAY)
  const range = timeRange(item)
  const carried = !item.completed && item.plannedFor < TODAY
  const meta: string[] = []
  if (fixed) {
    const time = timeLabel(item)
    if (time) meta.push(time)
    if (range?.place) meta.push(range.place)
  } else {
    if (carried) meta.push(`From ${relativeDay(item.plannedFor, TODAY)}`)
    if (isPlannedPastDue(item)) meta.push("Planned after it's due")
    const minutes = minutesLabel(item.estimatedMinutes)
    if (minutes) meta.push(minutes)
  }
  const days = Array.from({ length: 7 }, (_, offset) => addDaysIsoDate(TODAY, offset))
  const due = item.dueAt ? item.dueAt.slice(0, 10) : null
  const dueClock = dueTime(item)
  return (
    <li
      className="sw-row"
      style={hueStyle(item.courseId)}
      data-done={item.completed || undefined}
      data-open={open || undefined}
    >
      <div className="sw-row-line">
        {fixed ? (
          <span className="sw-fixed" aria-hidden>
            <Clock3 size={12} strokeWidth={2} />
          </span>
        ) : (
          <button
            type="button"
            className="sw-check"
            aria-pressed={item.completed}
            aria-label={
              item.completed ? `Mark ${item.title} not done` : `Mark ${item.title} done`
            }
            onClick={() => onToggle(item.id)}
          >
            <Check size={12} strokeWidth={2.5} aria-hidden />
          </button>
        )}
        <button
          type="button"
          className="sw-row-body"
          aria-expanded={open}
          onClick={() => setOpen(!open)}
        >
          <span className="sw-row-title">
            {item.kind === "exam" && <span className="sw-kind">Exam · </span>}
            {item.title}
          </span>
          <span className="sw-row-meta">
            {showCourse && (
              <span className="sw-row-course">
                <SubjectIcon course={courseById(item.courseId)} />
                {shortCode(item.courseId)}
              </span>
            )}
            {meta.map((part) => (
              <span key={part}>{part}</span>
            ))}
          </span>
        </button>
        {note && (
          <span className="sw-due" data-urgency={note.urgency}>
            {note.text}
          </span>
        )}
      </div>
      {open && (
        <div className="sw-row-more">
          {fixed ? (
            <p className="sw-more-line">
              {capitalise(relativeDay(item.plannedFor, TODAY))}, {timeLabel(item)}
              {range?.place ? ` · ${range.place}` : ""}. Fixed time, so it stays put.
            </p>
          ) : (
            <>
              <div className="sw-daypick" role="radiogroup" aria-label="Work on it">
                {days.map((day, index) => (
                  <button
                    key={day}
                    type="button"
                    role="radio"
                    aria-checked={item.plannedFor === day}
                    onClick={() => onMove(item.id, day)}
                  >
                    <span>{index === 0 ? "Today" : weekdayName(day).slice(0, 3)}</span>
                    <span className="sw-daypick-num">{Number(day.slice(8))}</span>
                  </button>
                ))}
              </div>
              <p className="sw-more-line">
                {due
                  ? `Due ${relativeDay(due, TODAY)}${dueClock ? ` at ${dueClock}` : ", end of day"}`
                  : "No deadline"}
                {item.source ? ` · from ${item.source}` : ""}
              </p>
            </>
          )}
        </div>
      )}
    </li>
  )
}

function CourseRow({
  course,
  items,
  onOpen,
}: {
  course: Course
  items: readonly WorkspaceItem[]
  onOpen: () => void
}) {
  const TODAY = useToday()
  const summary = courseSummary(course.id, items, TODAY)
  return (
    <li>
      <button
        type="button"
        className="sw-course-row"
        style={hueStyle(course.id)}
        onClick={onOpen}
      >
        <SubjectIcon course={course} size={16} />
        <span className="sw-course-name">{courseName(course)}</span>
        <span className="sw-course-next">{summary.open > 0 ? summary.open : ""}</span>
        <ArrowRight
          size={14}
          strokeWidth={1.75}
          className="sw-course-arrow"
          aria-hidden
        />
      </button>
    </li>
  )
}

function WeekView({
  items,
  onMove,
}: {
  items: readonly WorkspaceItem[]
  onMove: (id: string, day: string) => void
}) {
  const TODAY = useToday()
  const clock = useClock()
  const now = new Date(clock())
  const entries = React.useMemo(() => calendarItems(items, TODAY), [items, TODAY])
  const byId = React.useMemo(
    () => new Map(entries.map((entry) => [entry.id, entry])),
    [entries],
  )
  const events: EventCalendarEvent[] = entries.map((entry) => ({
    id: entry.id,
    title: entry.title,
    start: entry.start,
    end: entry.end,
    location: entry.location,
    tone: "muted",
  }))
  return (
    <div className="sw-page sw-page-wide">
      <section className="sw-hero sw-hero-compact">
        <h1 className="sw-date sw-date-small">The next seven days</h1>
        <p className="sw-lede">
          Drag a task to another day. Lectures, exams and shifts stay where they are.
        </p>
      </section>
      <div className="sw-calendar" ref={pinBar}>
        <EventCalendar
          events={events}
          defaultView="week"
          now={now}
          weekStartsOn={parseIso(TODAY).getDay() as 0 | 1 | 2 | 3 | 4 | 5 | 6}
          minHour={8}
          maxHour={21}
          hourHeight={48}
          scrollToHour={8}
          confirmMoves={false}
          shortcuts={false}
          eventClassName={({ event }) => {
            const entry = byId.get(event.id)
            return entry
              ? `sw-ev sw-ev-${entry.kind} sw-hue-${entry.courseId}`
              : undefined
          }}
          renderEvent={({ event }) => {
            const entry = byId.get(event.id)
            if (!entry) return null
            return (
              <span className="sw-ev-inner">
                <span className="sw-ev-title">
                  <SubjectIcon course={courseById(entry.courseId)} size={12} />
                  <span className="sw-ev-text">
                    {entry.kind === "task"
                      ? `${shortCode(entry.courseId)} · ${entry.title}`
                      : entry.title}
                  </span>
                </span>
                {entry.location && <span className="sw-ev-meta">{entry.location}</span>}
              </span>
            )
          }}
          onEventMove={(event) => {
            const entry = byId.get(event.id)
            if (entry?.itemId) onMove(entry.itemId, localIsoDate(event.start.getTime()))
          }}
        >
          <EventCalendarToolbar />
          <EventCalendarGrid />
        </EventCalendar>
      </div>
    </div>
  )
}

function pinBar(node: HTMLDivElement | null): (() => void) | undefined {
  const bar = node?.querySelector<HTMLElement>('[data-slot="event-calendar-toolbar"]')
  if (!node || !bar) return
  const set = () => node.style.setProperty("--sw-cal-bar", `${bar.offsetHeight}px`)
  set()
  const observer = new ResizeObserver(set)
  observer.observe(bar)
  return () => observer.disconnect()
}

function revealActions(node: HTMLDivElement | null) {
  node?.scrollIntoView({ block: "nearest" })
}

type Card =
  | { readonly kind: "recall"; readonly spot: WeakSpot }
  | { readonly kind: "quiz"; readonly question: QuizQuestion }

function buildDeck(
  courseId: CourseId | null,
  spots: readonly WeakSpot[],
): readonly Card[] {
  const fits = (id: CourseId) => courseId === null || id === courseId
  const recall: Card[] = spots
    .filter((spot) => !spot.mastered && fits(spot.courseId))
    .map((spot) => ({ kind: "recall", spot }))
  const quiz: Card[] = DEFAULT_QUIZ_QUESTIONS.filter((question) =>
    fits(question.courseId),
  ).map((question) => ({
    kind: "quiz",
    question,
  }))
  return [...recall, ...quiz]
}

function StudyView({
  courseId,
  weakSpots,
  onWeakSpots,
  onCourse,
}: {
  courseId: CourseId | null
  weakSpots: readonly WeakSpot[]
  onWeakSpots: (spots: readonly WeakSpot[]) => void
  onCourse: (id: CourseId | null) => void
}) {
  const clock = useClock()
  const [deck] = React.useState(() => buildDeck(courseId, weakSpots))
  const [index, setIndex] = React.useState(0)
  const [revealed, setRevealed] = React.useState(false)
  const [recall, setRecall] = React.useState<ActiveRecallState | null>(null)
  const [again, setAgain] = React.useState(0)
  const card = deck[index] ?? null
  const studyCourses = COURSES.filter(
    (course) =>
      !course.isLifeHub &&
      (weakSpots.some((spot) => spot.courseId === course.id && !spot.mastered) ||
        DEFAULT_QUIZ_QUESTIONS.some((question) => question.courseId === course.id)),
  )

  React.useEffect(() => {
    setRevealed(false)
    setRecall(card?.kind === "quiz" ? startActiveRecall(card.question) : null)
  }, [card])

  const next = React.useCallback(() => setIndex((value) => value + 1), [])

  React.useEffect(() => {
    const active = document.activeElement
    if (active instanceof HTMLElement && active.closest(".sw-tabs, .sw-chips"))
      active.blur()
  }, [])

  const grade = React.useCallback(
    (gotIt: boolean) => {
      if (!card || card.kind !== "recall") return
      const now = clock()
      if (gotIt) onWeakSpots(markMastered(weakSpots, card.spot.id, now))
      else {
        setAgain((value) => value + 1)
        onWeakSpots(recordWeakSpot(weakSpots, { ...card.spot }, now))
      }
      next()
    },
    [card, weakSpots, onWeakSpots, next, clock],
  )

  const choose = React.useCallback(
    (choice: number) => {
      if (!recall || recall.status !== "active") return
      const result = answerQuizAndUpdateWeakSpots(recall, choice, weakSpots, clock())
      setRecall(result.state)
      onWeakSpots(result.weakSpots)
      if (result.state.status === "answered" && !result.state.isCorrect)
        setAgain((value) => value + 1)
    },
    [recall, weakSpots, onWeakSpots, clock],
  )

  React.useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (!card || event.metaKey || event.ctrlKey || event.altKey) return
      if (isTyping(event.target)) return
      const target = event.target as HTMLElement | null
      if (
        target &&
        target.tagName === "BUTTON" &&
        (event.key === " " || event.key === "Enter")
      )
        return
      if (card.kind === "recall") {
        if (event.key === " " && !revealed) {
          event.preventDefault()
          setRevealed(true)
        } else if (revealed && event.key === "1") grade(false)
        else if (revealed && event.key === "2") grade(true)
      } else if (recall?.status === "active") {
        const pick = "1234abcd".indexOf(event.key.toLowerCase())
        if (pick !== -1 && pick % 4 < card.question.choices.length) choose(pick % 4)
      } else if (
        recall?.status === "answered" &&
        (event.key === "Enter" || event.key === " ")
      ) {
        event.preventDefault()
        next()
      }
    }
    window.addEventListener("keydown", onKey)
    return () => window.removeEventListener("keydown", onKey)
  }, [card, revealed, recall, grade, choose, next])

  const course = card
    ? courseById(card.kind === "recall" ? card.spot.courseId : card.question.courseId)
    : null

  return (
    <div className="sw-page sw-study">
      <div className="sw-study-head">
        <div className="sw-chips" role="radiogroup" aria-label="Course">
          {[null, ...studyCourses.map((entry) => entry.id)].map((id) => (
            <button
              key={id ?? "all"}
              type="button"
              role="radio"
              aria-checked={courseId === id}
              className="sw-chip"
              style={id ? hueStyle(id) : undefined}
              onClick={() => onCourse(id)}
            >
              {id && <SubjectIcon course={courseById(id)} />}
              {id ? courseById(id).code : "Everything"}
            </button>
          ))}
        </div>
        {deck.length > 0 && card && (
          <span className="sw-study-count">
            {index + 1} of {deck.length}
          </span>
        )}
      </div>
      {deck.length > 0 && (
        <span className="sw-progress-track sw-study-track">
          <span
            className="sw-progress-fill"
            style={{ transform: `scaleX(${Math.min(index, deck.length) / deck.length})` }}
          />
        </span>
      )}

      {!card ? (
        <section className="sw-study-end">
          <h1 className="sw-date sw-date-small">
            {deck.length === 0 ? "Nothing to review" : "That's the set"}
          </h1>
          <p className="sw-lede">
            {deck.length === 0
              ? "Questions you miss show up here, so you only ever study what you don't know yet."
              : again === 0
                ? `${deck.length} cards, all correct. Nice work.`
                : `${deck.length} cards. ${again} will come back next time, the rest are done.`}
          </p>
        </section>
      ) : (
        <section
          className="sw-card"
          key={index}
          style={course ? hueStyle(course.id) : undefined}
        >
          <p className="sw-card-topic">
            {course && <SubjectIcon course={course} />}
            {course?.code} ·{" "}
            {card.kind === "recall" ? card.spot.topic : card.question.topic}
          </p>
          {card.kind === "recall" ? (
            <>
              <p className="sw-card-q">{card.spot.prompt}</p>
              {revealed ? (
                <>
                  <p className="sw-card-a">{card.spot.answer}</p>
                  <p className="sw-card-src">{card.spot.sourceCitation}</p>
                  <div className="sw-card-actions" ref={revealActions}>
                    <Button
                      variant="tinted"
                      size="30"
                      press="scale"
                      onClick={() => grade(false)}
                    >
                      Again <kbd className="sw-kbd">1</kbd>
                    </Button>
                    <Button
                      variant="inverse"
                      size="30"
                      press="scale"
                      onClick={() => grade(true)}
                    >
                      Got it <kbd className="sw-kbd sw-kbd-inverse">2</kbd>
                    </Button>
                  </div>
                </>
              ) : (
                <div className="sw-card-actions" ref={revealActions}>
                  <Button
                    variant="inverse"
                    size="30"
                    press="scale"
                    onClick={() => setRevealed(true)}
                  >
                    Show answer <kbd className="sw-kbd sw-kbd-inverse">Space</kbd>
                  </Button>
                </div>
              )}
            </>
          ) : (
            <>
              <p className="sw-card-q">{card.question.prompt}</p>
              <div className="sw-choices">
                {card.question.choices.map((choice, choiceIndex) => {
                  const state =
                    recall?.status !== "answered"
                      ? undefined
                      : choiceIndex === card.question.correctIndex
                        ? "right"
                        : choiceIndex === recall.selectedChoiceIndex
                          ? "wrong"
                          : "idle"
                  return (
                    <button
                      key={choice}
                      type="button"
                      className="sw-choice"
                      data-state={state}
                      disabled={recall?.status === "answered"}
                      onClick={() => choose(choiceIndex)}
                    >
                      <span className="sw-choice-letter">
                        {String.fromCharCode(65 + choiceIndex)}
                      </span>
                      {choice}
                      {state === "right" && (
                        <Check
                          size={15}
                          strokeWidth={2.25}
                          className="sw-choice-mark"
                          aria-label="Correct answer"
                        />
                      )}
                      {state === "wrong" && (
                        <X
                          size={15}
                          strokeWidth={2.25}
                          className="sw-choice-mark"
                          aria-label="Your answer"
                        />
                      )}
                    </button>
                  )
                })}
              </div>
              {recall?.status === "answered" && (
                <>
                  <div className="sw-explain">
                    <p className="sw-explain-head">
                      {recall.isCorrect
                        ? "Right."
                        : "Not quite. It'll come back next time."}
                    </p>
                    <p>{card.question.explanation}</p>
                    <p className="sw-card-src">{card.question.citedSource.label}</p>
                  </div>
                  <div className="sw-card-actions" ref={revealActions}>
                    <Button variant="inverse" size="30" press="scale" onClick={next}>
                      Next <kbd className="sw-kbd sw-kbd-inverse">Enter</kbd>
                    </Button>
                  </div>
                </>
              )}
            </>
          )}
        </section>
      )}
    </div>
  )
}

function CourseView(
  props: RowActions & {
    course: Course
    items: readonly WorkspaceItem[]
    weakSpots: readonly WeakSpot[]
    onStudy: () => void
  },
) {
  const TODAY = useToday()
  const { course, items, weakSpots } = props
  const resources = resourcesFor(course.id)
  const mine = items.filter((item) => item.courseId === course.id)
  const groups = groupByDay(mine, TODAY, 14).filter((group) => group.items.length > 0)
  const summary = courseSummary(course.id, items, TODAY)
  const cards = buildDeck(course.id, weakSpots).length
  const lecture = nextLecture(course.id)
  return (
    <div className="sw-page" style={hueStyle(course.id)}>
      <section className="sw-hero">
        <p className="sw-eyebrow">
          <SubjectIcon course={course} size={15} />
          {course.isLifeHub ? "Everything else" : course.code}
        </p>
        <h1 className="sw-date">{courseName(course)}</h1>
        <p className="sw-lede">
          {[course.professor, lecture].filter(Boolean).join(" · ") ||
            "Errands, work shifts and the rest of life."}
        </p>
      </section>

      <div className="sw-grid">
        <div className="sw-days">
          {groups.length === 0 ? (
            <p className="sw-empty">Nothing open here.</p>
          ) : (
            groups.map((group) => (
              <section key={group.key} className="sw-day">
                <h2 className="sw-day-title">
                  {group.title}
                  {group.note && <span>{group.note}</span>}
                </h2>
                <ul className="sw-list">
                  {group.items.map((item) => (
                    <TaskRow key={item.id} item={item} showCourse={false} {...props} />
                  ))}
                </ul>
              </section>
            ))
          )}
        </div>
        <aside className="sw-side">
          {resources.some((entry) => entry.kind === "draft") && (
            <section>
              <h2 className="sw-side-title">Working on</h2>
              <ResourceList
                entries={resources.filter((entry) => entry.kind === "draft")}
              />
            </section>
          )}
          <section>
            <h2 className="sw-side-title">Materials</h2>
            <ResourceList entries={resources.filter((entry) => entry.kind !== "draft")} />
          </section>
          {cards > 0 && (
            <button type="button" className="sw-practice" onClick={props.onStudy}>
              <span>
                Practice {cards} question{cards === 1 ? "" : "s"}
                {summary.urgency !== "none" ? ` · ${summary.next}` : ""}
              </span>
              <ArrowRight size={14} strokeWidth={1.75} aria-hidden />
            </button>
          )}
          <SaveStudySheet course={course} weakSpots={weakSpots} />
          <GetHelp course={course} />
        </aside>
      </div>
    </div>
  )
}

const RESOURCE_ICONS: Readonly<Record<Resource["kind"], LucideIcon>> = {
  draft: FilePen,
  slides: Presentation,
  reading: BookOpen,
  notes: NotebookPen,
  link: Link2,
}

function ResourceList({ entries }: { entries: readonly Resource[] }) {
  return (
    <ul className="sw-resources">
      {entries.map((entry) => {
        const Icon = RESOURCE_ICONS[entry.kind]
        return (
          <li key={entry.id} className="sw-resource">
            <span className="sw-resource-icon">
              <Icon size={15} strokeWidth={1.6} aria-hidden />
            </span>
            <span className="sw-resource-text">
              <span className="sw-resource-title">{entry.title}</span>
              <span className="sw-resource-meta">{entry.meta}</span>
            </span>
          </li>
        )
      })}
    </ul>
  )
}

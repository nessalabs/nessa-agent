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
} from "lucide-react"

import {
  addDaysIsoDate,
  answerQuizAndUpdateWeakSpots,
  createSampleWeakSpots,
  DEFAULT_QUIZ_QUESTIONS,
  isFixedTimeEvent,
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
  type WorkspaceItem,
} from "../workspace"
import { SubjectIcon } from "./subject"
import {
  calendarItems,
  countdowns,
  courseById,
  COURSES,
  courseSummary,
  dueNote,
  dueTime,
  groupByDay,
  heroSentence,
  localIsoDate,
  longDate,
  lookFor,
  minutesLabel,
  nextLecture,
  relativeDay,
  resourcesFor,
  sampleItems,
  timeLabel,
  timeRange,
  todayProgress,
  upNext,
  weekdayName,
  type Resource,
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

const FOCUS_SECONDS = 25 * 60

const HUE_CLASSES = COURSES.map(
  (course) => `.sw-hue-${course.id}{--hue:${lookFor(course.id).hue}}`,
).join("")

function hueStyle(courseId: CourseId): React.CSSProperties {
  return { "--hue": lookFor(courseId).hue } as React.CSSProperties
}

function codeOf(courseId: CourseId): string {
  const course = courseById(courseId)
  return course.isLifeHub ? "Life" : course.code
}

function capitalise(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1)
}

export function App({ clock }: { clock: () => number }) {
  return (
    <ClockContext.Provider value={clock}>
      <Workspace />
    </ClockContext.Provider>
  )
}

const ClockContext = React.createContext<() => number>(() => 0)

function useClock(): () => number {
  return React.useContext(ClockContext)
}

let TODAY = ""

function Workspace() {
  const clock = useClock()
  TODAY = localIsoDate(new Date(clock()))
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
      const before = items
      const item = items.find((entry) => entry.id === id)
      setItems(toggleItemCompleted(items, id))
      if (item && !item.completed) say("Done", () => setItems(before))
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
      const before = items
      setItems(result.items)
      say(`Moved to ${relativeDay(day, TODAY)}`, () => setItems(before))
    },
    [items, say],
  )

  const tabs = [
    { name: "today", label: "Today" },
    { name: "week", label: "Week" },
    { name: "study", label: "Study" },
  ] as const

  const rowActions = { onToggle: toggleDone, onMove: moveTo }
  const focusItem = upNext(items, TODAY)

  return (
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
            onOpenResource={(entry) => say(`Opening ${entry.title}`)}
          />
        )}
      </main>

      <Dock
        item={focusItem}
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
  item,
  onDone,
  onAdd,
}: {
  item: WorkspaceItem | null
  onDone: (id: string) => void
  onAdd: (items: readonly WorkspaceItem[]) => void
}) {
  const clock = useClock()
  const [text, setText] = React.useState("")
  const [tucked, setTucked] = React.useState(false)
  const [running, setRunning] = React.useState(false)
  const [left, setLeft] = React.useState(FOCUS_SECONDS)
  const [focusId, setFocusId] = React.useState<string | null>(null)
  const inputRef = React.useRef<HTMLInputElement>(null)
  const parsed = text.trim() ? splitBrainDump(text, { defaultPlannedFor: TODAY }) : []

  if (item && focusId !== item.id) {
    setFocusId(item.id)
    setRunning(false)
    setLeft(FOCUS_SECONDS)
  }

  React.useEffect(() => {
    if (!running) return
    const timer = window.setInterval(
      () => setLeft((value) => Math.max(0, value - 1)),
      1000,
    )
    return () => window.clearInterval(timer)
  }, [running])
  React.useEffect(() => {
    if (left === 0) setRunning(false)
  }, [left])

  React.useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement | null
      if (target && /INPUT|TEXTAREA/.test(target.tagName)) return
      if (event.key === "n" && !event.metaKey && !event.ctrlKey && !event.altKey) {
        event.preventDefault()
        setTucked(false)
        window.requestAnimationFrame(() => inputRef.current?.focus())
      }
    }
    window.addEventListener("keydown", onKey)
    return () => window.removeEventListener("keydown", onKey)
  }, [])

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

  const started = running || left < FOCUS_SECONDS
  const time = `${Math.floor(left / 60)}:${String(left % 60).padStart(2, "0")}`

  if (tucked) {
    return (
      <button
        type="button"
        className="sw-dock-tab"
        aria-label="Show the add and focus bar"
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
              <span className="sw-capture-code">{codeOf(entry.courseId)}</span>
              <span className="sw-capture-title">{entry.title}</span>
            </li>
          ))}
        </ul>
      )}
      {item && started && (
        <div className="sw-dock-focus" style={hueStyle(item.courseId)}>
          <SubjectIcon course={courseById(item.courseId)} size={14} />
          <span className="sw-focus-label">
            {left === 0 ? "Time for a break" : "Focusing on"}
          </span>
          <span className="sw-focus-title">{item.title}</span>
          <button type="button" className="sw-dock-link" onClick={() => onDone(item.id)}>
            <Check size={13} strokeWidth={2.25} aria-hidden />
            Done
          </button>
        </div>
      )}
      <form
        className="sw-dock-row"
        onSubmit={(event) => {
          event.preventDefault()
          submit()
        }}
      >
        <Plus size={16} strokeWidth={1.75} className="sw-dock-plus" aria-hidden />
        <input
          ref={inputRef}
          className="sw-capture-input"
          value={text}
          placeholder="Add something… “CS 220 pset 6, email Dr. Patel”"
          aria-label="Add to today"
          onChange={(event) => setText(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Escape") {
              if (text) setText("")
              else inputRef.current?.blur()
            }
          }}
        />
        {parsed.length > 0 ? (
          <button type="submit" className="sw-focus-btn sw-focus-main" aria-label="Add">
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
            aria-label={running ? "Pause focus" : `Focus 25 minutes on ${item.title}`}
            title={running ? "Pause" : `Focus 25 min on ${item.title}`}
            onClick={() => {
              if (left === 0) setLeft(FOCUS_SECONDS)
              setRunning(!running)
            }}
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
      </form>
    </section>
  )
}

function TaskRow({
  item,
  showCourse,
  onToggle,
  onMove,
}: RowActions & { item: WorkspaceItem; showCourse: boolean }) {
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
                {codeOf(item.courseId)}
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
        <span className="sw-course-name">
          {course.isLifeHub ? "Life & admin" : course.title}
        </span>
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
  const clock = useClock()
  const now = new Date(clock())
  const entries = React.useMemo(() => calendarItems(items, TODAY), [items])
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
      <div className="sw-calendar">
        <EventCalendar
          events={events}
          defaultView="week"
          now={now}
          weekStartsOn={now.getDay() as 0 | 1 | 2 | 3 | 4 | 5 | 6}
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
                  {entry.kind === "task"
                    ? `${codeOf(entry.courseId)} · ${entry.title}`
                    : entry.title}
                </span>
                {entry.location && <span className="sw-ev-meta">{entry.location}</span>}
              </span>
            )
          }}
          onEventMove={(event) => {
            const entry = byId.get(event.id)
            if (entry?.itemId) onMove(entry.itemId, localIsoDate(event.start))
          }}
        >
          <EventCalendarToolbar />
          <EventCalendarGrid />
        </EventCalendar>
      </div>
    </div>
  )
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
                  <div className="sw-card-actions">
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
                <div className="sw-card-actions">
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
                  <div className="sw-card-actions">
                    <Button
                      variant="inverse"
                      size="30"

                      press="scale"
                      onClick={next}
                    >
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
    onOpenResource: (entry: Resource) => void
  },
) {
  const { course, items, weakSpots } = props
  const resources = resourcesFor(course.id)
  const mine = items.filter((item) => item.courseId === course.id)
  const groups = groupByDay(mine, TODAY, 14).filter((group) => group.items.length > 0)
  const summary = courseSummary(course.id, items, TODAY)
  const toReview = weakSpots.filter(
    (spot) => spot.courseId === course.id && !spot.mastered,
  ).length
  const quizCount = DEFAULT_QUIZ_QUESTIONS.filter(
    (question) => question.courseId === course.id,
  ).length
  const cards = toReview + quizCount
  const lecture = nextLecture(course.id)
  return (
    <div className="sw-page" style={hueStyle(course.id)}>
      <section className="sw-hero">
        <p className="sw-eyebrow">
          <SubjectIcon course={course} size={15} />
          {course.isLifeHub ? "Everything else" : course.code}
        </p>
        <h1 className="sw-date">{course.isLifeHub ? "Life & admin" : course.title}</h1>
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
                onOpen={props.onOpenResource}
              />
            </section>
          )}
          <section>
            <h2 className="sw-side-title">Materials</h2>
            <ResourceList
              entries={resources.filter((entry) => entry.kind !== "draft")}
              onOpen={props.onOpenResource}
            />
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

function ResourceList({
  entries,
  onOpen,
}: {
  entries: readonly Resource[]
  onOpen: (entry: Resource) => void
}) {
  return (
    <ul className="sw-resources">
      {entries.map((entry) => {
        const Icon = RESOURCE_ICONS[entry.kind]
        return (
          <li key={entry.id}>
            <button type="button" className="sw-resource" onClick={() => onOpen(entry)}>
              <span className="sw-resource-icon">
                <Icon size={15} strokeWidth={1.6} aria-hidden />
              </span>
              <span className="sw-resource-text">
                <span className="sw-resource-title">{entry.title}</span>
                <span className="sw-resource-meta">{entry.meta}</span>
              </span>
            </button>
          </li>
        )
      })}
    </ul>
  )
}

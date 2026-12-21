import {
  addDaysIsoDate,
  createSampleWorkspaceItems,
  DEFAULT_COURSES,
  exportWeakSpotsMarkdown,
  extractDatePart,
  isFixedTimeEvent,
  isOnTodayList,
  LIFE_ADMIN_COURSE_ID,
  type Course,
  type CourseId,
  type WeakSpot,
  type WorkspaceItem,
} from "../workspace"

export interface CourseLook {
  readonly hue: string
  readonly glyph: "leaf" | "graph" | "sigma" | "columns" | "home"
  readonly lectures: readonly Lecture[]
}

export interface Lecture {
  readonly weekday: number
  readonly start: string
  readonly end: string
  readonly room: string
}

export const COURSE_LOOKS: Readonly<Record<CourseId, CourseLook>> = {
  "bio-104": {
    hue: "#6f9a7f",
    glyph: "leaf",
    lectures: [1, 3, 5].map((weekday) => ({
      weekday,
      start: "10:00",
      end: "10:50",
      room: "Science 108",
    })),
  },
  "cs-220": {
    hue: "#7584c9",
    glyph: "graph",
    lectures: [2, 4].map((weekday) => ({
      weekday,
      start: "13:00",
      end: "14:15",
      room: "Engineering 2",
    })),
  },
  "math-241": {
    hue: "#a07aa8",
    glyph: "sigma",
    lectures: [1, 3].map((weekday) => ({
      weekday,
      start: "14:00",
      end: "15:15",
      room: "Hall B204",
    })),
  },
  "hist-115": {
    hue: "#c08a68",
    glyph: "columns",
    lectures: [2, 4].map((weekday) => ({
      weekday,
      start: "11:00",
      end: "12:15",
      room: "Humanities 3",
    })),
  },
  [LIFE_ADMIN_COURSE_ID]: { hue: "#8a919b", glyph: "home", lectures: [] },
}

export const COURSES: readonly Course[] = DEFAULT_COURSES

export function courseById(id: CourseId): Course {
  return (
    COURSES.find((course) => course.id === id) ??
    COURSES.find((course) => course.isLifeHub) ??
    COURSES[0]
  )
}

export function courseName(course: Course): string {
  return course.isLifeHub ? "Life & admin" : course.title
}

export function shortCode(courseId: CourseId): string {
  const course = courseById(courseId)
  return course.isLifeHub ? "Life" : course.code
}

export function lookFor(id: CourseId): CourseLook {
  return Object.hasOwn(COURSE_LOOKS, id)
    ? COURSE_LOOKS[id]
    : COURSE_LOOKS[LIFE_ADMIN_COURSE_ID]
}

export function sampleItems(today: string): readonly WorkspaceItem[] {
  const yesterday = addDaysIsoDate(today, -1)
  const inTwo = addDaysIsoDate(today, 2)
  const inThree = addDaysIsoDate(today, 3)
  const inFour = addDaysIsoDate(today, 4)
  const extra: readonly WorkspaceItem[] = [
    {
      id: "item-bio-prelab",
      title: "Pre-lab reading: spectrophotometer calibration",
      courseId: "bio-104",
      kind: "reading",
      dueAt: `${yesterday}T23:59:00Z`,
      plannedFor: yesterday,
      completed: false,
      source: "Canvas",
      estimatedMinutes: 20,
    },
    {
      id: "item-bio-midterm",
      title: "Cell Biology midterm",
      courseId: "bio-104",
      kind: "exam",
      dueAt: `${inFour}T15:30:00Z`,
      plannedFor: inFour,
      completed: false,
      timeWindow: "15:30–17:00 · Science 108",
      source: "Registrar",
    },
    {
      id: "item-cs-prep",
      title: "Skim the amortized analysis slides",
      courseId: "cs-220",
      kind: "reading",
      dueAt: null,
      plannedFor: inThree,
      completed: false,
      estimatedMinutes: 25,
    },
    {
      id: "item-life-transit",
      title: "Renew the winter transit pass",
      courseId: LIFE_ADMIN_COURSE_ID,
      kind: "admin",
      dueAt: null,
      plannedFor: inTwo,
      completed: false,
      estimatedMinutes: 10,
    },
  ]
  return [...createSampleWorkspaceItems(today), ...extra]
}

const WEEKDAYS = [
  "Sunday",
  "Monday",
  "Tuesday",
  "Wednesday",
  "Thursday",
  "Friday",
  "Saturday",
]
const MONTHS = [
  "January",
  "February",
  "March",
  "April",
  "May",
  "June",
  "July",
  "August",
  "September",
  "October",
  "November",
  "December",
]

export function parseIso(iso: string): Date {
  const [y, m, d] = iso.split("-").map(Number)
  return new Date(y, m - 1, d)
}

export function weekdayName(iso: string): string {
  return WEEKDAYS[parseIso(iso).getDay()]
}

export function longDate(iso: string): string {
  const date = parseIso(iso)
  return `${MONTHS[date.getMonth()]} ${date.getDate()}`
}

export function daysBetween(from: string, to: string): number {
  return Math.round((parseIso(to).getTime() - parseIso(from).getTime()) / 86_400_000)
}

export function relativeDay(iso: string, today: string): string {
  const diff = daysBetween(today, iso)
  if (diff === 0) return "today"
  if (diff === 1) return "tomorrow"
  if (diff === -1) return "yesterday"
  if (diff > 1 && diff < 7) return weekdayName(iso)
  return `${WEEKDAYS[parseIso(iso).getDay()].slice(0, 3)}, ${longDate(iso)}`
}

export function clock(hhmm: string): string {
  const [h, m] = hhmm.split(":").map(Number)
  const suffix = h >= 12 ? "pm" : "am"
  const hour = h % 12 === 0 ? 12 : h % 12
  return m === 0 ? `${hour} ${suffix}` : `${hour}:${String(m).padStart(2, "0")} ${suffix}`
}

export function timeRange(
  item: WorkspaceItem,
): { start: string; end: string; place?: string } | null {
  if (!item.timeWindow) return null
  const [times, place] = item.timeWindow.split("·").map((part) => part.trim())
  const [start, end] = times.split(/[–-]/).map((part) => part.trim())
  if (!start || !end) return null
  return { start, end, place }
}

export function timeLabel(item: WorkspaceItem): string | null {
  const range = timeRange(item)
  if (!range) return null
  return `${clock(range.start)} – ${clock(range.end)}`
}

export function dueTime(item: WorkspaceItem): string | null {
  if (!item.dueAt) return null
  const time = item.dueAt.slice(11, 16)
  return time === "23:59" ? null : clock(time)
}

export type Urgency = "none" | "soon" | "now" | "late"

export interface DueNote {
  readonly text: string
  readonly urgency: Urgency
}

export function dueNote(item: WorkspaceItem, today: string): DueNote | null {
  if (item.completed) return null
  if (isFixedTimeEvent(item.kind)) return null
  const due = extractDatePart(item.dueAt)
  if (!due) return null
  const diff = daysBetween(today, due)
  if (diff < 0) return { text: `Was due ${relativeDay(due, today)}`, urgency: "late" }
  if (diff === 0) return { text: "Due today", urgency: "now" }
  if (diff === 1) return { text: "Due tomorrow", urgency: "soon" }
  return { text: `Due ${relativeDay(due, today)}`, urgency: "none" }
}

export function minutesLabel(minutes: number | undefined): string | null {
  if (!minutes) return null
  if (minutes < 60) return `${minutes} min`
  const h = Math.floor(minutes / 60)
  const m = minutes % 60
  return m === 0 ? `${h} hr` : `${h} hr ${m} min`
}

export interface DayGroup {
  readonly key: string
  readonly title: string
  readonly note: string | null
  readonly items: readonly WorkspaceItem[]
}

function sortWithinDay(a: WorkspaceItem, b: WorkspaceItem): number {
  const fa = isFixedTimeEvent(a.kind) ? 1 : 0
  const fb = isFixedTimeEvent(b.kind) ? 1 : 0
  if (fa !== fb) return fa - fb
  return (a.dueAt ?? "9999").localeCompare(b.dueAt ?? "9999")
}

export function groupByDay(
  items: readonly WorkspaceItem[],
  today: string,
  horizonDays = 6,
): readonly DayGroup[] {
  const open = items.filter((item) => !item.completed)
  const groups: DayGroup[] = []
  const behind = open
    .filter((item) => isOnTodayList(item, today) && item.plannedFor < today)
    .sort(sortWithinDay)
  for (let offset = 0; offset <= horizonDays; offset += 1) {
    const day = addDaysIsoDate(today, offset)
    const planned = open.filter((item) => item.plannedFor === day).sort(sortWithinDay)
    const dayItems = offset === 0 ? [...behind, ...planned] : planned
    if (dayItems.length === 0 && offset > 0) continue
    const title = offset === 0 ? "Today" : offset === 1 ? "Tomorrow" : weekdayName(day)
    groups.push({
      key: day,
      title,
      note: offset < 2 ? null : longDate(day),
      items: dayItems,
    })
  }
  const later = open
    .filter((item) => item.plannedFor > addDaysIsoDate(today, horizonDays))
    .sort((a, b) => a.plannedFor.localeCompare(b.plannedFor))
  if (later.length > 0)
    groups.push({ key: "later", title: "Later", note: null, items: later })
  return groups
}

const NUMBER_WORDS = [
  "No",
  "One",
  "Two",
  "Three",
  "Four",
  "Five",
  "Six",
  "Seven",
  "Eight",
  "Nine",
]

function countWords(n: number, noun: string): string {
  const word = n < NUMBER_WORDS.length ? NUMBER_WORDS[n] : String(n)
  return `${word} ${noun}${n === 1 ? "" : "s"}`
}

export function heroSentence(items: readonly WorkspaceItem[], today: string): string {
  const tasks = items.filter((item) => isOnTodayList(item, today))
  const fixed = items.filter(
    (item) => !item.completed && isFixedTimeEvent(item.kind) && item.plannedFor === today,
  )
  let first =
    tasks.length === 0
      ? "Nothing left on your plate today"
      : `${countWords(tasks.length, "thing")} to do today`
  if (fixed.length > 0) {
    const event = fixed[0]
    const range = timeRange(event)
    const what =
      event.kind === "shift"
        ? "your shift"
        : `your ${courseById(event.courseId).code} exam`
    first += `${tasks.length === 0 ? ", apart from" : ", plus"} ${what}${range ? ` at ${clock(range.start)}` : ""}`
  }
  const exam = items
    .filter((item) => item.kind === "exam" && !item.completed && item.plannedFor > today)
    .sort((a, b) => a.plannedFor.localeCompare(b.plannedFor))[0]
  if (!exam) return `${first}.`
  const course = courseById(exam.courseId)
  const when = relativeDay(exam.plannedFor, today)
  const day = when === "tomorrow" ? "tomorrow" : `on ${when}`
  return `${first}. ${course.code} exam ${day}.`
}

export interface CourseSummary {
  readonly next: string
  readonly urgency: Urgency
  readonly open: number
}

export function courseSummary(
  courseId: CourseId,
  items: readonly WorkspaceItem[],
  today: string,
): CourseSummary {
  const open = items.filter((item) => item.courseId === courseId && !item.completed)
  const exam = open
    .filter((item) => item.kind === "exam" && item.plannedFor >= today)
    .sort((a, b) => a.plannedFor.localeCompare(b.plannedFor))[0]
  const deadline = open
    .filter((item) => !isFixedTimeEvent(item.kind) && item.dueAt)
    .sort((a, b) => (a.dueAt ?? "").localeCompare(b.dueAt ?? ""))[0]
  const tasks = open.filter((item) => !isFixedTimeEvent(item.kind)).length
  if (exam && daysBetween(today, exam.plannedFor) <= 4) {
    const diff = daysBetween(today, exam.plannedFor)
    return {
      next: `Exam ${relativeDay(exam.plannedFor, today)}`,
      urgency: diff <= 2 ? "now" : "soon",
      open: tasks,
    }
  }
  if (deadline) {
    const due = extractDatePart(deadline.dueAt) ?? today
    const diff = daysBetween(today, due)
    return {
      next: diff < 0 ? "Overdue" : `Due ${relativeDay(due, today)}`,
      urgency: diff < 0 ? "late" : diff <= 1 ? "soon" : "none",
      open: tasks,
    }
  }
  return { next: tasks > 0 ? "No deadlines" : "All clear", urgency: "none", open: tasks }
}

export interface CalendarItem {
  readonly id: string
  readonly title: string
  readonly start: Date
  readonly end: Date
  readonly courseId: CourseId
  readonly kind: "lecture" | "exam" | "shift" | "task"
  readonly location?: string
  readonly itemId?: string
}

function at(iso: string, hhmm: string): Date {
  const date = parseIso(iso)
  const [h, m] = hhmm.split(":").map(Number)
  date.setHours(h, m, 0, 0)
  return date
}

export function calendarItems(
  items: readonly WorkspaceItem[],
  weekStart: string,
): readonly CalendarItem[] {
  const out: CalendarItem[] = []
  for (let offset = 0; offset < 14; offset += 1) {
    const day = addDaysIsoDate(weekStart, offset - 7)
    const weekday = parseIso(day).getDay()
    for (const course of COURSES) {
      for (const lecture of lookFor(course.id).lectures) {
        if (lecture.weekday !== weekday) continue
        out.push({
          id: `lecture-${course.id}-${day}`,
          title: `${course.code} lecture`,
          start: at(day, lecture.start),
          end: at(day, lecture.end),
          courseId: course.id,
          kind: "lecture",
          location: lecture.room,
        })
      }
    }
  }
  for (const item of items) {
    if (item.completed && !isFixedTimeEvent(item.kind)) continue
    const range = timeRange(item)
    if (isFixedTimeEvent(item.kind) && range) {
      out.push({
        id: item.id,
        itemId: item.id,
        title: item.title,
        start: at(item.plannedFor, range.start),
        end: at(item.plannedFor, range.end),
        courseId: item.courseId,
        kind: item.kind === "exam" ? "exam" : "shift",
        location: range.place,
      })
      continue
    }
    const start = parseIso(item.plannedFor)
    const end = parseIso(addDaysIsoDate(item.plannedFor, 1))
    out.push({
      id: item.id,
      itemId: item.id,
      title: item.title,
      start,
      end,
      courseId: item.courseId,
      kind: "task",
    })
  }
  return out
}

export function nextLecture(courseId: CourseId): string | null {
  const lectures = lookFor(courseId).lectures
  if (lectures.length === 0) return null
  const days = lectures.map((lecture) => WEEKDAYS[lecture.weekday].slice(0, 3)).join(", ")
  return `${days} · ${clock(lectures[0].start)} · ${lectures[0].room}`
}

export function upNext(
  items: readonly WorkspaceItem[],
  today: string,
): WorkspaceItem | null {
  const open = items.filter((item) => isOnTodayList(item, today))
  open.sort((a, b) => (a.dueAt ?? "9999").localeCompare(b.dueAt ?? "9999"))
  return open[0] ?? null
}

export function todayProgress(
  items: readonly WorkspaceItem[],
  today: string,
): { done: number; total: number } {
  const mine = items.filter(
    (item) =>
      isOnTodayList(item, today) ||
      (item.completed && !isFixedTimeEvent(item.kind) && item.plannedFor === today),
  )
  return { done: mine.filter((item) => item.completed).length, total: mine.length }
}

export interface Countdown {
  readonly id: string
  readonly label: string
  readonly code: string
  readonly courseId: CourseId
  readonly when: string
  readonly days: number
}

export function countdowns(
  items: readonly WorkspaceItem[],
  today: string,
): readonly Countdown[] {
  return items
    .filter(
      (item) =>
        !item.completed &&
        (item.kind === "exam" || (item.dueAt && !isFixedTimeEvent(item.kind))),
    )
    .map((item) => {
      const day =
        item.kind === "exam"
          ? item.plannedFor
          : (extractDatePart(item.dueAt) ?? item.plannedFor)
      return {
        id: item.id,
        label: item.title,
        code: shortCode(item.courseId),
        courseId: item.courseId,
        when: relativeDay(day, today),
        days: daysBetween(today, day),
      }
    })
    .filter((entry) => entry.days >= 0 && entry.days <= 7)
    .sort((a, b) => a.days - b.days)
}

export interface Resource {
  readonly id: string
  readonly title: string
  readonly kind: "draft" | "slides" | "reading" | "notes" | "link"
  readonly meta: string
}

const RESOURCES: Readonly<Record<CourseId, readonly Resource[]>> = {
  "bio-104": [
    {
      id: "bio-draft",
      title: "Enzyme kinetics lab report",
      kind: "draft",
      meta: "Edited 2 hours ago · 640 words",
    },
    {
      id: "bio-slides",
      title: "Lecture 6: Chemiosmotic coupling",
      kind: "slides",
      meta: "Slides · Canvas",
    },
    {
      id: "bio-reading",
      title: "Alberts, ch. 14: Energy conversion",
      kind: "reading",
      meta: "Reading · pages 753–790",
    },
    {
      id: "bio-notes",
      title: "Midterm review notes",
      kind: "notes",
      meta: "Your notes · 12 pages",
    },
  ],
  "cs-220": [
    {
      id: "cs-draft",
      title: "Problem set 5: shortest paths",
      kind: "draft",
      meta: "Edited yesterday · 3 of 5 done",
    },
    {
      id: "cs-slides",
      title: "Lecture 11: Amortized analysis",
      kind: "slides",
      meta: "Slides · course site",
    },
    {
      id: "cs-link",
      title: "Visualgo: graph traversal",
      kind: "link",
      meta: "visualgo.net",
    },
    {
      id: "cs-notes",
      title: "Graph algorithms cheat sheet",
      kind: "notes",
      meta: "Your notes",
    },
  ],
  "math-241": [
    {
      id: "math-notes",
      title: "Midterm II formula sheet",
      kind: "notes",
      meta: "Your notes · 2 pages",
    },
    {
      id: "math-slides",
      title: "Recitation 7: change of variables",
      kind: "slides",
      meta: "Slides · Canvas",
    },
    {
      id: "math-reading",
      title: "Stewart, ch. 15.7–15.9",
      kind: "reading",
      meta: "Reading · triple integrals",
    },
  ],
  "hist-115": [
    {
      id: "hist-draft",
      title: "Response paper: Bretton Woods",
      kind: "draft",
      meta: "Edited 3 days ago · outline",
    },
    {
      id: "hist-reading",
      title: "Bretton Woods conference transcript",
      kind: "reading",
      meta: "Primary source · 28 pages",
    },
    { id: "hist-link", title: "IMF archives", kind: "link", meta: "imf.org" },
  ],
  [LIFE_ADMIN_COURSE_ID]: [
    {
      id: "life-shifts",
      title: "Library shift schedule",
      kind: "link",
      meta: "Campus Work",
    },
    {
      id: "life-transit",
      title: "Transit pass renewal",
      kind: "link",
      meta: "Student services",
    },
  ],
}

export function resourcesFor(courseId: CourseId): readonly Resource[] {
  return Object.hasOwn(RESOURCES, courseId) ? RESOURCES[courseId] : []
}

export function studySheet(
  course: Course,
  weakSpots: readonly WeakSpot[],
): { readonly name: string; readonly content: string } {
  const title = course.isLifeHub
    ? courseName(course)
    : `${course.code} ${courseName(course)}`
  const spots = exportWeakSpotsMarkdown(
    weakSpots.filter((spot) => spot.courseId === course.id),
  ).replace(/^# Weak Spots\n\n/, "")
  return {
    name: `${title} study sheet.md`.replaceAll("/", "-"),
    content: `# ${title}: study sheet\n\n${spots}\n`,
  }
}

export interface SheetSave {
  readonly requestId: string
  readonly sheet: { readonly name: string; readonly content: string }
}

export function sheetSave(
  failed: SheetSave | undefined,
  fresh: () => SheetSave,
): SheetSave {
  return failed ?? fresh()
}

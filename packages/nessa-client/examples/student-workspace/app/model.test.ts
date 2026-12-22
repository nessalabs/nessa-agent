import { describe, expect, it } from "vitest"

import { LIFE_ADMIN_COURSE_ID, type WeakSpot, type WorkspaceItem } from "../workspace"
import {
  courseById,
  courseName,
  dueNote,
  groupByDay,
  heroSentence,
  minutesLabel,
  sheetSave,
  shortCode,
  studySheet,
  todayProgress,
  upNext,
} from "./model"

const TODAY = "2026-12-20"

function item(overrides: Partial<WorkspaceItem> & { id: string }): WorkspaceItem {
  return {
    title: overrides.id,
    courseId: "bio-104",
    kind: "assignment",
    dueAt: null,
    plannedFor: TODAY,
    completed: false,
    ...overrides,
  }
}

const items: readonly WorkspaceItem[] = [
  item({ id: "carried", plannedFor: "2026-12-19", dueAt: "2026-12-19T23:59:00Z" }),
  item({ id: "soon", dueAt: "2026-12-21T23:59:00Z" }),
  item({ id: "done", completed: true }),
  item({ id: "later", plannedFor: "2026-12-23" }),
  item({ id: "far", plannedFor: "2027-01-10" }),
  item({
    id: "shift",
    courseId: LIFE_ADMIN_COURSE_ID,
    kind: "shift",
    timeWindow: "16:00–19:00 · Main Library",
  }),
]

describe("student workspace presentation", () => {
  it("[MNTAPP-004|test|student-workspace-today] folds carried work into Today and leaves done items out", () => {
    const groups = groupByDay(items, TODAY)
    expect(groups.map((group) => group.title)).toEqual(["Today", "Wednesday", "Later"])
    expect(groups[0].items.map((entry) => entry.id)).toEqual(["carried", "soon", "shift"])
    expect(groups.flatMap((group) => group.items).some((entry) => entry.completed)).toBe(
      false,
    )
  })

  it("[MNTAPP-004|test|student-workspace-today] picks the most urgent open task and counts today's progress", () => {
    expect(upNext(items, TODAY)?.id).toBe("carried")
    expect(todayProgress(items, TODAY)).toEqual({ done: 1, total: 3 })
    expect(upNext([items[2], items[5]], TODAY)).toBeNull()
    expect(heroSentence(items, TODAY)).toMatch(/^Two things to do today, plus your shift/)
  })

  it("[MNTAPP-004|test|student-workspace-today] writes due dates and durations in plain words", () => {
    expect(dueNote(items[0], TODAY)).toEqual({
      text: "Was due yesterday",
      urgency: "late",
    })
    expect(dueNote(items[1], TODAY)).toEqual({ text: "Due tomorrow", urgency: "soon" })
    expect(dueNote(items[5], TODAY)).toBeNull()
    expect(minutesLabel(65)).toBe("1 hr 5 min")
    expect(minutesLabel(120)).toBe("2 hr")
    expect(minutesLabel(20)).toBe("20 min")
  })

  it("[MNTAPP-004|test|student-workspace-today] names the Life hub in one place and falls back to it", () => {
    expect(shortCode(LIFE_ADMIN_COURSE_ID)).toBe("Life")
    expect(shortCode("bio-104")).toBe("BIO 104")
    expect(courseName(courseById(LIFE_ADMIN_COURSE_ID))).toBe("Life & admin")
    expect(courseById("no-such-course").isLifeHub).toBe(true)
  })
})

describe("a study sheet (PLUGIN-003)", () => {
  const spot = (courseId: string, topic: string, mastered = false): WeakSpot => ({
    id: topic,
    courseId,
    courseCode: courseId.toUpperCase(),
    topic,
    prompt: `What is ${topic}?`,
    answer: `${topic} is it.`,
    sourceCitation: "Lecture 3",
    mistakeCount: 2,
    mastered,
    createdAtMs: 0,
    updatedAtMs: 0,
    masteredAtMs: null,
  })

  it("holds this course's open weak spots under a name with no slash", () => {
    const course = courseById("bio-104")
    const sheet = studySheet(course, [
      spot("bio-104", "Osmosis"),
      spot("bio-104", "Mitosis", true),
      spot("cs-220", "Heaps"),
    ])
    expect(sheet.name).toBe(
      `${course.code} ${courseName(course)} study sheet.md`.replaceAll("/", "-"),
    )
    expect(sheet.name).not.toContain("/")
    expect(
      sheet.content.startsWith(`# ${course.code} ${courseName(course)}: study sheet\n\n`),
    ).toBe(true)
    expect(sheet.content).toContain("Osmosis")
    expect(sheet.content).not.toContain("Mitosis")
    expect(sheet.content).not.toContain("Heaps")
  })

  it("says so when nothing is open", () => {
    expect(studySheet(courseById(LIFE_ADMIN_COURSE_ID), []).content).toBe(
      "# Life & admin: study sheet\n\nNo active weak spots.\n",
    )
  })

  it("retries a failed save with its own request and sheet, and starts afresh after", () => {
    const failed = {
      requestId: "study-sheet-bio-104-1",
      sheet: { name: "a.md", content: "a" },
    }
    const fresh = () => ({
      requestId: "study-sheet-bio-104-2",
      sheet: { name: "b.md", content: "b" },
    })
    expect(sheetSave(failed, fresh)).toBe(failed)
    expect(sheetSave(undefined, fresh)).toEqual(fresh())
  })
})

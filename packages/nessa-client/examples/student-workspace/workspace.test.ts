import { createHash } from "node:crypto"
import { readFileSync } from "node:fs"
import { dirname, resolve } from "node:path"
import { fileURLToPath } from "node:url"
import { NessaConnectionClosedError } from "@nessa/client"
import { describe, expect, it, vi } from "vitest"
import {
  DEFAULT_COURSES,
  DEFAULT_QUIZ_QUESTIONS,
  LIFE_ADMIN_COURSE_ID,
  StudentGatewayBridge,
  addDaysIsoDate,
  answerActiveRecall,
  answerQuizAndUpdateWeakSpots,
  createSampleWeakSpots,
  createSampleWorkspaceItems,
  exportWeakSpotsAnkiCsv,
  exportWeakSpotsMarkdown,
  idleActiveRecall,
  isFixedTimeEvent,
  isPlannedPastDue,
  isOnTodayList,
  localIsoDate,
  itemsForThisWeek,
  itemsPlannedForToday,
  markMastered,
  moveDoDate,
  recordWeakSpot,
  removeWeakSpot,
  splitBrainDump,
  startActiveRecall,
  toggleItemCompleted,
  type StudentGatewayClient,
  type WorkspaceItem,
} from "./workspace.js"

const FIXED_NOW_MS = Date.UTC(2026, 11, 18, 15, 30, 0)
const TODAY = localIsoDate(FIXED_NOW_MS)
const YESTERDAY_FOR_LIST = addDaysIsoDate(TODAY, -1)
const TOMORROW = addDaysIsoDate(TODAY, 1)
const NEXT_WEEK = addDaysIsoDate(TODAY, 8)
const HERE = dirname(fileURLToPath(import.meta.url))

function revokedError(): NessaConnectionClosedError {
  return new NessaConnectionClosedError(4002, "credential_revoked")
}

function fakeGatewayClient(overrides?: {
  health?: () => Promise<{ ok: boolean }>
  list?: () => Promise<{
    conversations: Array<{
      conversationId: string
      title?: string
      running: boolean
      updatedAtMs: number
      channelId?: string
    }>
    complete: boolean
    serverNowMs: number
  }>
  voiceStatus?: () => Promise<{ keySaved: boolean; model: string }>
  closedWith?: Error
}) {
  let closeListener: (error: Error) => void = () => {}
  const fake = {
    server: {
      health: vi.fn(overrides?.health ?? (async () => ({ ok: true }))),
    },
    conversation: {
      list: vi.fn(
        overrides?.list ??
          (async () => ({
            conversations: [
              {
                conversationId: "00000000-0000-4000-8000-000000000001",
                title: "BIO 104 Lab Notes",
                running: false,
                updatedAtMs: FIXED_NOW_MS,
              },
            ],
            complete: true,
            serverNowMs: FIXED_NOW_MS,
          })),
      ),
    },
    voice: {
      status: vi.fn(
        overrides?.voiceStatus ??
          (async () => ({ keySaved: true, model: "gpt-4o-realtime" })),
      ),
    },
    close: vi.fn(),
    onClose: (next: (error: Error) => void) => {
      closeListener = next
      if (overrides?.closedWith) next(overrides.closedWith)
      return () => {}
    },
  } as unknown as StudentGatewayClient

  return {
    fake,
    triggerClose: (error: Error) => closeListener(error),
  }
}

describe("student-workspace core domain", () => {
  it("[MNTAPP-004|test|student-workspace-core] separates mutable Do-Date from immutable Hard Due-Date and refuses moving exams or shifts", () => {
    const items = createSampleWorkspaceItems(TODAY)
    const lab = items.find((item) => item.id === "item-bio-lab")!
    const exam = items.find((item) => item.id === "item-math-exam")!
    const shift = items.find((item) => item.id === "item-life-shift")!

    expect(isFixedTimeEvent(lab.kind)).toBe(false)
    expect(isFixedTimeEvent(exam.kind)).toBe(true)
    expect(isFixedTimeEvent(shift.kind)).toBe(true)

    const moved = moveDoDate(items, lab.id, NEXT_WEEK)
    expect(moved.ok).toBe(true)
    if (!moved.ok) return
    expect(moved.item.plannedFor).toBe(NEXT_WEEK)
    expect(moved.item.dueAt).toBe(lab.dueAt)
    expect(lab.plannedFor).toBe(TODAY)
    expect(isPlannedPastDue(moved.item)).toBe(true)

    const completed = toggleItemCompleted(moved.items, lab.id)
    const completedLab = completed.find((item) => item.id === lab.id)!
    expect(completedLab.completed).toBe(true)
    expect(isPlannedPastDue(completedLab)).toBe(false)

    const examAttempt = moveDoDate(items, exam.id, TOMORROW)
    expect(examAttempt).toEqual({
      ok: false,
      reason: "fixed_time_event",
      itemId: exam.id,
      kind: "exam",
    })

    const shiftAttempt = moveDoDate(items, shift.id, TOMORROW)
    expect(shiftAttempt).toEqual({
      ok: false,
      reason: "fixed_time_event",
      itemId: shift.id,
      kind: "shift",
    })

    expect(moveDoDate(items, "missing-id", TOMORROW)).toEqual({
      ok: false,
      reason: "item_not_found",
      itemId: "missing-id",
    })
    expect(moveDoDate(items, lab.id, "2026-02-30")).toEqual({
      ok: false,
      reason: "invalid_date",
      itemId: lab.id,
    })

    const todayItems = itemsPlannedForToday(items, TODAY)
    expect(todayItems.map((item) => item.id)).toContain("item-bio-lab")
    expect(todayItems.map((item) => item.id)).not.toContain("item-hist-reading")

    const carried = { ...lab, plannedFor: YESTERDAY_FOR_LIST }
    expect(isOnTodayList(carried, TODAY)).toBe(true)
    expect(isOnTodayList({ ...carried, completed: true }, TODAY)).toBe(false)
    expect(isOnTodayList({ ...carried, plannedFor: TOMORROW }, TODAY)).toBe(false)
    expect(isOnTodayList(exam, TODAY)).toBe(false)
    expect(localIsoDate(FIXED_NOW_MS)).toMatch(/^\d{4}-\d{2}-\d{2}$/)

    const weekItems = itemsForThisWeek(items, TODAY)
    expect(weekItems.map((item) => item.id)).toContain("item-hist-reading")
    expect(weekItems.map((item) => item.id)).toContain("item-math-exam")
  })

  it("[MNTAPP-004|test|student-workspace-core] splits compound brain dumps by course code or professor surname with Life & Admin fallback", () => {
    const basic = splitBrainDump(
      "email prof patel about lab extension and buy oat milk",
      {
        courses: DEFAULT_COURSES,
        nowMs: FIXED_NOW_MS,
      },
    )

    expect(basic).toHaveLength(2)
    expect(basic[0]).toEqual({
      title: "email prof patel about lab extension",
      courseId: "bio-104",
      courseCode: "BIO 104",
      courseTitle: "Cellular Biology",
      kind: "lab",
      matchedBy: "professor_surname",
      plannedFor: TODAY,
      dueAt: null,
    })
    expect(basic[1]).toEqual({
      title: "buy oat milk",
      courseId: LIFE_ADMIN_COURSE_ID,
      courseCode: "LIFE",
      courseTitle: "Life & Admin",
      kind: "admin",
      matchedBy: "life_admin",
      plannedFor: TODAY,
      dueAt: null,
    })

    const compound = splitBrainDump(
      "read CS220 slides; MATH-241 midterm prep, email Prof. Okafor and book dentist",
      { defaultPlannedFor: TOMORROW },
    )
    expect(
      compound.map((entry) => [entry.courseCode, entry.matchedBy, entry.kind]),
    ).toEqual([
      ["CS 220", "course_code", "reading"],
      ["MATH 241", "course_code", "assignment"],
      ["HIST 115", "professor_surname", "assignment"],
      ["LIFE", "life_admin", "admin"],
    ])
    expect(compound.every((entry) => entry.plannedFor === TOMORROW)).toBe(true)
    expect(
      splitBrainDump("bio midterm review; pick up library shift swap", {
        defaultPlannedFor: TODAY,
      }).map((entry) => isFixedTimeEvent(entry.kind)),
    ).toEqual([false, false])
    expect(splitBrainDump("  ; ,  \n  ", { nowMs: FIXED_NOW_MS })).toEqual([])
  })

  it("[MNTAPP-004|test|student-workspace-core] deduplicates weak spots, supports mastery and removal, and exports Markdown and Anki CSV", () => {
    let spots = createSampleWeakSpots(FIXED_NOW_MS)
    expect(spots).toHaveLength(2)

    spots = recordWeakSpot(
      spots,
      {
        courseId: "BIO-104",
        courseCode: "BIO 104",
        topic: "  Oxidative   phosphorylation   uncouplers ",
        prompt: 'Why does "DNP", an uncoupler, raise O2 uptake?',
        answer: "Proton gradient collapses, removing back-pressure\non Complexes I-IV.",
        sourceCitation: "BIO 104 · Lecture 6, Slide 14",
      },
      FIXED_NOW_MS + 1_000,
    )
    expect(spots).toHaveLength(2)
    const bioSpot = spots.find((spot) => spot.courseId === "bio-104")!
    expect(bioSpot.mistakeCount).toBe(3)
    expect(bioSpot.mastered).toBe(false)

    spots = markMastered(spots, "ws-math-241-jacobian", FIXED_NOW_MS + 2_000)
    expect(spots.find((spot) => spot.id === "ws-math-241-jacobian")!.mastered).toBe(true)

    const activeMarkdown = exportWeakSpotsMarkdown(spots)
    expect(activeMarkdown).toContain("## [BIO 104] Oxidative phosphorylation uncouplers")
    expect(activeMarkdown).toContain("3x missed")
    expect(activeMarkdown).not.toContain("Cylindrical vs spherical Jacobian")

    const allMarkdown = exportWeakSpotsMarkdown(spots, { includeMastered: true })
    expect(allMarkdown).toContain("Cylindrical vs spherical Jacobian")
    expect(allMarkdown).toContain("Mastered")

    const activeCsv = exportWeakSpotsAnkiCsv(spots)
    const csvLines = activeCsv.split("\n")
    expect(csvLines[0]).toBe("Front,Back,Tags")
    expect(csvLines).toHaveLength(2)
    expect(csvLines[1]).toContain('""DNP""')
    expect(csvLines[1]).not.toContain("\n")
    expect(csvLines[1]).toContain('"bio-104 weak-spot active"')

    spots = recordWeakSpot(
      spots,
      {
        courseId: "math-241",
        courseCode: "MATH 241",
        topic: "Cylindrical vs spherical Jacobian",
        prompt: "Jacobian in spherical coordinates?",
        answer: "rho^2 sin(phi)",
        sourceCitation: "MATH 241 · Recitation 7",
      },
      FIXED_NOW_MS + 3_000,
    )
    const reopened = spots.find((spot) => spot.id === "ws-math-241-jacobian")!
    expect(reopened.mastered).toBe(false)
    expect(reopened.mistakeCount).toBe(2)

    spots = removeWeakSpot(spots, bioSpot.id)
    spots = removeWeakSpot(spots, reopened.id)
    expect(spots).toEqual([])
    expect(exportWeakSpotsMarkdown(spots)).toBe("# Weak Spots\n\nNo active weak spots.")
  })

  it("[MNTAPP-004|test|student-workspace-core] spoiler-blurs cited sources while active recall is unanswered and records misses", () => {
    const question = DEFAULT_QUIZ_QUESTIONS[0]
    expect(idleActiveRecall.spoilerBlur).toBe(false)

    const active = startActiveRecall(question)
    expect(active.status).toBe("active")
    expect(active.spoilerBlur).toBe(true)

    const invalid = answerActiveRecall(active, 99)
    expect(invalid.state).toBe(active)
    expect(invalid.state.spoilerBlur).toBe(true)

    const right = answerActiveRecall(active, question.correctIndex)
    expect(right.state.status).toBe("answered")
    expect(right.state.spoilerBlur).toBe(false)
    expect(right.state.isCorrect).toBe(true)
    expect(right.recordedWeakSpot).toBeNull()

    const wrongIndex = question.correctIndex === 0 ? 1 : 0
    const updated = answerQuizAndUpdateWeakSpots(active, wrongIndex, [], FIXED_NOW_MS)
    expect(updated.state.status).toBe("answered")
    expect(updated.state.spoilerBlur).toBe(false)
    expect(updated.state.isCorrect).toBe(false)
    expect(updated.weakSpots).toHaveLength(1)
    expect(updated.weakSpots[0].topic).toBe(question.topic)
    expect(updated.weakSpots[0].sourceCitation).toBe(question.citedSource.label)
  })

  it("reads conversations and voice status when connected and degrades cleanly offline or when revoked", async () => {
    const offlineBridge = new StudentGatewayBridge(async () => fakeGatewayClient().fake)
    expect(await offlineBridge.snapshot()).toEqual({
      phase: "offline",
      healthy: false,
      conversations: [],
    })

    const { fake, triggerClose } = fakeGatewayClient()
    const bridge = new StudentGatewayBridge(async () => fake)
    await bridge.connect("secret")
    const live = await bridge.snapshot()
    expect(live).toEqual({
      phase: "connected",
      healthy: true,
      conversations: [
        {
          conversationId: "00000000-0000-4000-8000-000000000001",
          title: "BIO 104 Lab Notes",
          running: false,
          updatedAtMs: FIXED_NOW_MS,
        },
      ],
      voice: { keySaved: true, model: "gpt-4o-realtime" },
    })

    triggerClose(revokedError())
    expect(bridge.phase).toBe("revoked")
    expect(await bridge.snapshot()).toEqual({
      phase: "revoked",
      healthy: false,
      conversations: [],
      why: "credential_revoked",
    })

    const degraded = fakeGatewayClient({
      voiceStatus: async () => {
        throw new Error("forbidden")
      },
    })
    const degradedBridge = new StudentGatewayBridge(async () => degraded.fake)
    await degradedBridge.connect("key")
    expect(await degradedBridge.snapshot()).toEqual({
      phase: "connected",
      healthy: true,
      conversations: [
        {
          conversationId: "00000000-0000-4000-8000-000000000001",
          title: "BIO 104 Lab Notes",
          running: false,
          updatedAtMs: FIXED_NOW_MS,
        },
      ],
    })

    let resolveOpen!: (client: StudentGatewayClient) => void
    const pendingClient = fakeGatewayClient()
    const raceBridge = new StudentGatewayBridge(
      () => new Promise((resolve) => (resolveOpen = resolve)),
    )
    const connectPromise = raceBridge.connect("key")
    raceBridge.disconnect()
    resolveOpen(pendingClient.fake)
    await connectPromise
    expect(pendingClient.fake.close).toHaveBeenCalled()
    expect(raceBridge.phase).toBe("offline")
  })
})

describe("student-workspace AppPackage manifest and static page", () => {
  it("[MNTAPP-004|test|student-workspace-package] conforms to PackageManifest with exact SHA-256 and byte length and honors Nessa host tokens and CSP", () => {
    const manifestBytes = readFileSync(resolve(HERE, "manifest.json"))
    const manifest = JSON.parse(manifestBytes.toString("utf8")) as {
      schemaVersion: number
      appId: string
      packageVersion: string
      entrypoint: string
      icon: string | null
      server?: unknown
      requestedCapabilities: string[]
      desktop?: string[]
      assets: Array<{ path: string; sizeBytes: number; sha256: string }>
    }

    const allowedTopKeys = new Set([
      "schemaVersion",
      "appId",
      "packageVersion",
      "entrypoint",
      "icon",
      "server",
      "requestedCapabilities",
      "desktop",
      "assets",
    ])
    for (const key of Object.keys(manifest)) {
      expect(allowedTopKeys.has(key)).toBe(true)
    }

    expect(manifestBytes.byteLength).toBeLessThanOrEqual(64 * 1024)
    expect(manifest.schemaVersion).toBe(1)
    expect(manifest.appId).toMatch(/^[a-z0-9][a-z0-9_-]{0,63}$/)
    expect(manifest.appId).not.toBe("nessa")
    expect(manifest.packageVersion.trim().length).toBeGreaterThan(0)
    expect(manifest.entrypoint).toBe("index.html")
    expect(manifest.server).toBeUndefined()
    expect(manifest.requestedCapabilities).toEqual([
      "artifacts.change",
      "chats.change",
      "issues.change",
    ])
    expect(manifest.assets).toHaveLength(1)

    const asset = manifest.assets[0]
    expect(Object.keys(asset).sort()).toEqual(["path", "sha256", "sizeBytes"])
    expect(asset.path).toBe("index.html")

    const htmlBytes = readFileSync(resolve(HERE, "index.html"))
    const html = htmlBytes.toString("utf8")
    const expectedSha256 = createHash("sha256").update(htmlBytes).digest("hex")

    expect(asset.sizeBytes).toBe(htmlBytes.byteLength)
    expect(asset.sha256).toBe(expectedSha256)
    expect(asset.sha256).toMatch(/^[0-9a-f]{64}$/)
    expect(manifestBytes.byteLength + htmlBytes.byteLength).toBeLessThanOrEqual(
      2 * 1024 * 1024,
    )

    for (const variable of ["--background", "--foreground", "--nessa-font-sans"]) {
      expect(html).toContain(variable)
    }
    expect(html).toContain("nessa/host-context")
    const externalUrls = (html.match(/https?:\/\/[^\s"'<>]+/gi) ?? []).filter(
      (url) =>
        !url.startsWith("http://www.w3.org/") && url !== "https://react.dev/errors/",
    )
    expect(externalUrls).toEqual([])
    expect(html).not.toMatch(/<script\b[^>]*\bsrc=/i)
    expect(html).not.toMatch(/<link\b[^>]*\bhref=/i)
    expect(html).not.toMatch(/\bfetch\s*\(/i)
    expect(html).not.toMatch(/\bnew\s+WebSocket\s*\(/i)

    const checkItem: WorkspaceItem = {
      id: "check",
      title: "Sample",
      courseId: "bio-104",
      kind: "assignment",
      dueAt: `${TODAY}T23:59:00Z`,
      plannedFor: TOMORROW,
      completed: false,
    }
    expect(isPlannedPastDue(checkItem)).toBe(true)
  })
})

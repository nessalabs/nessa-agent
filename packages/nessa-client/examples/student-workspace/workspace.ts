import {
  ClientPlatform,
  ClientRole,
  ConnectionProfile,
  NessaClient,
  NessaClientConfig,
  Stage,
  SurfaceKind,
  type ConversationListResult,
  type HealthResult,
  type NessaConnectionClosedError,
  type VoiceStatus,
} from "@nessa/client"

export type Clock = () => number

export type CourseId = string

export interface Course {
  readonly id: CourseId
  readonly code: string
  readonly title: string
  readonly professor?: string
  readonly professorSurname?: string
  readonly isLifeHub?: boolean
}

export type ItemKind = "assignment" | "reading" | "lab" | "admin" | "exam" | "shift"

export type FixedTimeKind = "exam" | "shift"

export interface WorkspaceItem {
  readonly id: string
  readonly title: string
  readonly courseId: CourseId
  readonly kind: ItemKind
  readonly dueAt: string | null
  readonly plannedFor: string
  readonly completed: boolean
  readonly timeWindow?: string
  readonly source?: string
  readonly estimatedMinutes?: number
}

export type MoveDoDateFailureReason =
  "item_not_found" | "fixed_time_event" | "invalid_date"

export type MoveDoDateResult =
  | {
      readonly ok: true
      readonly items: readonly WorkspaceItem[]
      readonly item: WorkspaceItem
    }
  | {
      readonly ok: false
      readonly reason: MoveDoDateFailureReason
      readonly itemId: string
      readonly kind?: ItemKind
    }

export type BrainDumpMatchKind = "course_code" | "professor_surname" | "life_admin"

export interface RoutedBrainDumpItem {
  readonly title: string
  readonly courseId: CourseId
  readonly courseCode: string
  readonly courseTitle: string
  readonly kind: ItemKind
  readonly matchedBy: BrainDumpMatchKind
  readonly plannedFor: string
  readonly dueAt: string | null
}

export interface SplitBrainDumpOptions {
  readonly courses?: readonly Course[]
  readonly defaultPlannedFor?: string
  readonly nowMs?: number
}

export interface WeakSpot {
  readonly id: string
  readonly courseId: CourseId
  readonly courseCode: string
  readonly topic: string
  readonly prompt: string
  readonly answer: string
  readonly sourceCitation: string
  readonly mistakeCount: number
  readonly mastered: boolean
  readonly createdAtMs: number
  readonly updatedAtMs: number
  readonly masteredAtMs: number | null
}

export interface RecordWeakSpotInput {
  readonly id?: string
  readonly courseId: CourseId
  readonly courseCode: string
  readonly topic: string
  readonly prompt: string
  readonly answer: string
  readonly sourceCitation: string
}

export interface ExportWeakSpotsOptions {
  readonly includeMastered?: boolean
}

export interface QuizCitedSource {
  readonly label: string
  readonly excerpt: string
}

export interface QuizQuestion {
  readonly id: string
  readonly courseId: CourseId
  readonly courseCode: string
  readonly topic: string
  readonly prompt: string
  readonly choices: readonly string[]
  readonly correctIndex: number
  readonly explanation: string
  readonly citedSource: QuizCitedSource
}

export type ActiveRecallState =
  | {
      readonly status: "idle"
      readonly spoilerBlur: false
      readonly question: null
      readonly selectedChoiceIndex: null
      readonly isCorrect: null
    }
  | {
      readonly status: "active"
      readonly spoilerBlur: true
      readonly question: QuizQuestion
      readonly selectedChoiceIndex: null
      readonly isCorrect: null
    }
  | {
      readonly status: "answered"
      readonly spoilerBlur: false
      readonly question: QuizQuestion
      readonly selectedChoiceIndex: number
      readonly isCorrect: boolean
    }

export type StudentGatewayClient = Pick<
  NessaClient,
  "server" | "conversation" | "voice" | "close" | "onClose"
>

export type GatewayLinkPhase = "offline" | "connecting" | "connected" | "revoked"

export interface StudentConversationSummary {
  readonly conversationId: string
  readonly title: string
  readonly running: boolean
  readonly updatedAtMs: number
  readonly channelId?: string
}

export interface StudentGatewaySnapshot {
  readonly phase: GatewayLinkPhase
  readonly healthy: boolean
  readonly conversations: readonly StudentConversationSummary[]
  readonly voice?: {
    readonly keySaved: boolean
    readonly model: string
  }
  readonly why?: string
}

export const LIFE_ADMIN_COURSE_ID: CourseId = "life-admin"

export const DEFAULT_COURSES: readonly Course[] = [
  {
    id: "bio-104",
    code: "BIO 104",
    title: "Cellular Biology",
    professor: "Dr. Priya Patel",
    professorSurname: "Patel",
  },
  {
    id: "cs-220",
    code: "CS 220",
    title: "Systems & Algorithms",
    professor: "Prof. Marcus Chen",
    professorSurname: "Chen",
  },
  {
    id: "math-241",
    code: "MATH 241",
    title: "Multivariable Calculus",
    professor: "Dr. Elena Rostova",
    professorSurname: "Rostova",
  },
  {
    id: "hist-115",
    code: "HIST 115",
    title: "Modern World History",
    professor: "Prof. David Okafor",
    professorSurname: "Okafor",
  },
  {
    id: LIFE_ADMIN_COURSE_ID,
    code: "LIFE",
    title: "Life & Admin",
    isLifeHub: true,
  },
]

const ISO_DATE_PATTERN = /^(\d{4})-(\d{2})-(\d{2})$/
const MS_PER_DAY = 86_400_000

export function isoDateFromMs(ms: number): string {
  if (!Number.isFinite(ms)) {
    throw new RangeError("Timestamp must be a finite number")
  }
  return new Date(ms).toISOString().slice(0, 10)
}

export function localIsoDate(ms: number): string {
  if (!Number.isFinite(ms)) {
    throw new RangeError("Timestamp must be a finite number")
  }
  const date = new Date(ms)
  const month = String(date.getMonth() + 1).padStart(2, "0")
  const day = String(date.getDate()).padStart(2, "0")
  return `${date.getFullYear()}-${month}-${day}`
}

export function isValidIsoDate(value: string): boolean {
  const match = ISO_DATE_PATTERN.exec(value)
  if (!match) return false
  const year = Number(match[1])
  const month = Number(match[2])
  const day = Number(match[3])
  const utc = Date.UTC(year, month - 1, day)
  const check = new Date(utc)
  return (
    check.getUTCFullYear() === year &&
    check.getUTCMonth() === month - 1 &&
    check.getUTCDate() === day
  )
}

export function addDaysIsoDate(isoDate: string, days: number): string {
  if (!isValidIsoDate(isoDate)) {
    throw new RangeError(`Invalid ISO date: ${isoDate}`)
  }
  const match = ISO_DATE_PATTERN.exec(isoDate)
  if (!match) throw new RangeError(`Invalid ISO date: ${isoDate}`)
  const baseMs = Date.UTC(Number(match[1]), Number(match[2]) - 1, Number(match[3]))
  return isoDateFromMs(baseMs + days * MS_PER_DAY)
}

export function extractDatePart(value: string | null): string | null {
  if (!value) return null
  const prefix = value.slice(0, 10)
  return isValidIsoDate(prefix) ? prefix : null
}

export function isFixedTimeEvent(kind: ItemKind): kind is FixedTimeKind {
  return kind === "exam" || kind === "shift"
}

export function moveDoDate(
  items: readonly WorkspaceItem[],
  itemId: string,
  nextPlannedFor: string,
): MoveDoDateResult {
  if (!isValidIsoDate(nextPlannedFor)) {
    return { ok: false, reason: "invalid_date", itemId }
  }
  const index = items.findIndex((item) => item.id === itemId)
  if (index === -1) {
    return { ok: false, reason: "item_not_found", itemId }
  }
  const existing = items[index]
  if (isFixedTimeEvent(existing.kind)) {
    return {
      ok: false,
      reason: "fixed_time_event",
      itemId,
      kind: existing.kind,
    }
  }
  const updated: WorkspaceItem = {
    ...existing,
    plannedFor: nextPlannedFor,
  }
  const nextItems = items.map((item, idx) => (idx === index ? updated : item))
  return { ok: true, items: nextItems, item: updated }
}

export function toggleItemCompleted(
  items: readonly WorkspaceItem[],
  itemId: string,
): readonly WorkspaceItem[] {
  return items.map((item) =>
    item.id === itemId ? { ...item, completed: !item.completed } : item,
  )
}

export function isOnTodayList(item: WorkspaceItem, today: string): boolean {
  return !item.completed && !isFixedTimeEvent(item.kind) && item.plannedFor <= today
}

export function itemsPlannedForToday(
  items: readonly WorkspaceItem[],
  today: string,
): readonly WorkspaceItem[] {
  return items.filter((item) => item.plannedFor === today)
}

export function itemsForThisWeek(
  items: readonly WorkspaceItem[],
  today: string,
): readonly WorkspaceItem[] {
  const horizon = addDaysIsoDate(today, 6)
  return items.filter((item) => {
    const inPlannedWindow = item.plannedFor >= today && item.plannedFor <= horizon
    const duePart = extractDatePart(item.dueAt)
    const inDueWindow = duePart !== null && duePart >= today && duePart <= horizon
    return inPlannedWindow || inDueWindow
  })
}

export function isPlannedPastDue(item: WorkspaceItem): boolean {
  if (item.completed) return false
  const dueDate = extractDatePart(item.dueAt)
  if (dueDate === null) return false
  return item.plannedFor > dueDate
}

function escapeRegExp(text: string): string {
  return text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")
}

function courseCodePattern(code: string): RegExp {
  const trimmed = code.trim()
  const splitMatch = /^([A-Za-z]+)\s*[- ]*\s*(\d+[A-Za-z]?)$/.exec(trimmed)
  if (splitMatch) {
    return new RegExp(
      `\\b${escapeRegExp(splitMatch[1])}[\\s-]*${escapeRegExp(splitMatch[2])}\\b`,
      "i",
    )
  }
  return new RegExp(`\\b${escapeRegExp(trimmed).replace(/\\\s+/g, "[\\s-]+")}\\b`, "i")
}

function professorSurname(course: Course): string | null {
  const explicit = course.professorSurname?.trim()
  if (explicit) return explicit
  const full = course.professor?.trim()
  if (!full) return null
  const parts = full.split(/\s+/)
  const last = parts[parts.length - 1]?.replace(/[^A-Za-z'-]/g, "")
  return last && last.length > 0 ? last : null
}

function inferBrainDumpKind(segment: string, isLifeHub: boolean): ItemKind {
  if (/\b(lab|experiment)\b/i.test(segment)) return "lab"
  if (/\b(read|reading|chapter|slides?|textbook)\b/i.test(segment)) return "reading"
  return isLifeHub ? "admin" : "assignment"
}

export function splitBrainDump(
  input: string,
  options: SplitBrainDumpOptions = {},
): readonly RoutedBrainDumpItem[] {
  const courses = options.courses ?? DEFAULT_COURSES
  const lifeHub = courses.find((course) => course.isLifeHub) ?? {
    id: LIFE_ADMIN_COURSE_ID,
    code: "LIFE",
    title: "Life & Admin",
    isLifeHub: true,
  }
  const academicCourses = courses.filter((course) => !course.isLifeHub)
  const plannedFor =
    options.defaultPlannedFor && isValidIsoDate(options.defaultPlannedFor)
      ? options.defaultPlannedFor
      : options.nowMs !== undefined
        ? localIsoDate(options.nowMs)
        : ""

  const segments = input
    .split(/(?:\s*;\s*|\s*,\s*|\s+\band\b\s+|\r?\n+)/iu)
    .map((segment) => segment.trim())
    .filter((segment) => segment.length > 0)

  return segments.map((title) => {
    const byCode = academicCourses.find((course) =>
      courseCodePattern(course.code).test(title),
    )
    if (byCode) {
      return {
        title,
        courseId: byCode.id,
        courseCode: byCode.code,
        courseTitle: byCode.title,
        kind: inferBrainDumpKind(title, false),
        matchedBy: "course_code",
        plannedFor,
        dueAt: null,
      }
    }

    const byProfessor = academicCourses.find((course) => {
      const surname = professorSurname(course)
      if (!surname) return false
      const pattern = new RegExp(`\\b${escapeRegExp(surname)}\\b`, "i")
      return pattern.test(title)
    })
    if (byProfessor) {
      return {
        title,
        courseId: byProfessor.id,
        courseCode: byProfessor.code,
        courseTitle: byProfessor.title,
        kind: inferBrainDumpKind(title, false),
        matchedBy: "professor_surname",
        plannedFor,
        dueAt: null,
      }
    }

    return {
      title,
      courseId: lifeHub.id,
      courseCode: lifeHub.code,
      courseTitle: lifeHub.title,
      kind: inferBrainDumpKind(title, true),
      matchedBy: "life_admin",
      plannedFor,
      dueAt: null,
    }
  })
}

function normalizeToken(value: string): string {
  return value.trim().toLowerCase().replace(/\s+/g, " ")
}

export function weakSpotKey(courseId: string, topic: string): string {
  return `${normalizeToken(courseId)}::${normalizeToken(topic)}`
}

function makeWeakSpotId(
  spots: readonly WeakSpot[],
  courseId: string,
  topic: string,
): string {
  const slug = `${courseId}-${topic}`
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 40)
  const base = slug.length > 0 ? `ws-${slug}` : "ws-item"
  const existing = new Set(spots.map((spot) => spot.id))
  if (!existing.has(base)) return base
  let suffix = 2
  while (existing.has(`${base}-${suffix}`)) suffix += 1
  return `${base}-${suffix}`
}

export function recordWeakSpot(
  spots: readonly WeakSpot[],
  input: RecordWeakSpotInput,
  nowMs: number,
): readonly WeakSpot[] {
  const key = weakSpotKey(input.courseId, input.topic)
  const matchIndex = spots.findIndex(
    (spot) => weakSpotKey(spot.courseId, spot.topic) === key,
  )
  if (matchIndex !== -1) {
    const existing = spots[matchIndex]
    const updated: WeakSpot = {
      ...existing,
      prompt: input.prompt,
      answer: input.answer,
      sourceCitation: input.sourceCitation,
      mistakeCount: existing.mistakeCount + 1,
      mastered: false,
      updatedAtMs: nowMs,
      masteredAtMs: null,
    }
    return spots.map((spot, index) => (index === matchIndex ? updated : spot))
  }

  const created: WeakSpot = {
    id: input.id ?? makeWeakSpotId(spots, input.courseId, input.topic),
    courseId: input.courseId,
    courseCode: input.courseCode,
    topic: input.topic,
    prompt: input.prompt,
    answer: input.answer,
    sourceCitation: input.sourceCitation,
    mistakeCount: 1,
    mastered: false,
    createdAtMs: nowMs,
    updatedAtMs: nowMs,
    masteredAtMs: null,
  }
  return [...spots, created]
}

export function markMastered(
  spots: readonly WeakSpot[],
  id: string,
  nowMs: number,
): readonly WeakSpot[] {
  return spots.map((spot) =>
    spot.id === id
      ? {
          ...spot,
          mastered: true,
          masteredAtMs: nowMs,
          updatedAtMs: nowMs,
        }
      : spot,
  )
}

export function removeWeakSpot(
  spots: readonly WeakSpot[],
  id: string,
): readonly WeakSpot[] {
  return spots.filter((spot) => spot.id !== id)
}

function selectedWeakSpots(
  spots: readonly WeakSpot[],
  options?: ExportWeakSpotsOptions,
): readonly WeakSpot[] {
  return options?.includeMastered ? spots : spots.filter((spot) => !spot.mastered)
}

export function exportWeakSpotsMarkdown(
  spots: readonly WeakSpot[],
  options?: ExportWeakSpotsOptions,
): string {
  const rows = selectedWeakSpots(spots, options)
  if (rows.length === 0) {
    return "# Weak Spots\n\nNo active weak spots."
  }
  const sections = rows.map((spot) => {
    const status = spot.mastered ? "Mastered" : "Active"
    return [
      `## [${spot.courseCode}] ${spot.topic}`,
      `- **Status:** ${status} (${spot.mistakeCount}x missed)`,
      `- **Prompt:** ${spot.prompt}`,
      `- **Correction:** ${spot.answer}`,
      `- **Source:** ${spot.sourceCitation}`,
    ].join("\n")
  })
  return `# Weak Spots\n\n${sections.join("\n\n")}`
}

function escapeCsvField(value: string): string {
  const normalized = value.replace(/\r?\n/g, " ")
  return `"${normalized.replaceAll('"', '""')}"`
}

export function exportWeakSpotsAnkiCsv(
  spots: readonly WeakSpot[],
  options?: ExportWeakSpotsOptions,
): string {
  const rows = selectedWeakSpots(spots, options)
  const header = "Front,Back,Tags"
  const lines = rows.map((spot) => {
    const front = `[${spot.courseCode} · ${spot.topic}] ${spot.prompt}`
    const back = `${spot.answer} (Source: ${spot.sourceCitation})`
    const courseTag = spot.courseId
      .toLowerCase()
      .replace(/[^a-z0-9_-]+/g, "-")
      .replace(/^-+|-+$/g, "")
    const tags = [
      courseTag || "study",
      "weak-spot",
      spot.mastered ? "mastered" : "active",
    ]
      .filter(Boolean)
      .join(" ")
    return [escapeCsvField(front), escapeCsvField(back), escapeCsvField(tags)].join(",")
  })
  return [header, ...lines].join("\n")
}

export const idleActiveRecall: ActiveRecallState = {
  status: "idle",
  spoilerBlur: false,
  question: null,
  selectedChoiceIndex: null,
  isCorrect: null,
}

export function startActiveRecall(question: QuizQuestion): ActiveRecallState {
  return {
    status: "active",
    spoilerBlur: true,
    question,
    selectedChoiceIndex: null,
    isCorrect: null,
  }
}

export function answerActiveRecall(
  state: ActiveRecallState,
  choiceIndex: number,
): {
  readonly state: ActiveRecallState
  readonly recordedWeakSpot: RecordWeakSpotInput | null
} {
  if (state.status !== "active") {
    return { state, recordedWeakSpot: null }
  }
  if (
    !Number.isInteger(choiceIndex) ||
    choiceIndex < 0 ||
    choiceIndex >= state.question.choices.length
  ) {
    return { state, recordedWeakSpot: null }
  }
  const isCorrect = choiceIndex === state.question.correctIndex
  const nextState: ActiveRecallState = {
    status: "answered",
    spoilerBlur: false,
    question: state.question,
    selectedChoiceIndex: choiceIndex,
    isCorrect,
  }
  const recordedWeakSpot: RecordWeakSpotInput | null = isCorrect
    ? null
    : {
        courseId: state.question.courseId,
        courseCode: state.question.courseCode,
        topic: state.question.topic,
        prompt: state.question.prompt,
        answer: state.question.explanation,
        sourceCitation: state.question.citedSource.label,
      }
  return { state: nextState, recordedWeakSpot }
}

export function answerQuizAndUpdateWeakSpots(
  state: ActiveRecallState,
  choiceIndex: number,
  weakSpots: readonly WeakSpot[],
  nowMs: number,
): {
  readonly state: ActiveRecallState
  readonly weakSpots: readonly WeakSpot[]
} {
  const answered = answerActiveRecall(state, choiceIndex)
  if (!answered.recordedWeakSpot) {
    return { state: answered.state, weakSpots }
  }
  return {
    state: answered.state,
    weakSpots: recordWeakSpot(weakSpots, answered.recordedWeakSpot, nowMs),
  }
}

export function isCredentialRevokedError(error: unknown): boolean {
  const reason: NessaConnectionClosedError["closeReason"] | undefined =
    typeof error === "object" && error !== null && "closeReason" in error
      ? (error as NessaConnectionClosedError).closeReason
      : undefined
  return reason === "credential_revoked"
}

export class StudentGatewayBridge {
  #phase: GatewayLinkPhase = "offline"
  #version = 0
  #why: string | undefined
  #client: StudentGatewayClient | undefined
  #off: () => void = () => {}

  constructor(
    private readonly open: (credential: string) => Promise<StudentGatewayClient>,
  ) {}

  get phase(): GatewayLinkPhase {
    return this.#phase
  }

  get why(): string | undefined {
    return this.#why
  }

  async connect(credential: string): Promise<void> {
    if (this.#phase !== "offline") return
    this.#version += 1
    const attempt = this.#version
    this.#phase = "connecting"
    this.#why = undefined

    let client: StudentGatewayClient
    try {
      client = await this.open(credential)
    } catch (error) {
      if (this.#version !== attempt || this.#phase !== "connecting") return
      if (isCredentialRevokedError(error)) {
        this.#phase = "revoked"
        this.#why = "credential_revoked"
      } else {
        this.#phase = "offline"
        this.#why = error instanceof Error ? error.message : "connection_failed"
      }
      return
    }

    if (this.#version !== attempt || this.#phase !== "connecting") {
      client.close()
      return
    }

    this.#client = client
    this.#phase = "connected"
    this.#why = undefined

    const off = client.onClose((error) => {
      if (this.#client !== client || this.#version !== attempt) return
      if (isCredentialRevokedError(error)) {
        this.#markRevoked()
      } else {
        this.disconnect()
      }
    })
    if (this.#client === client && this.#version === attempt) {
      this.#off = off
    } else {
      off()
    }
  }

  disconnect(): void {
    if (this.#phase === "revoked") {
      this.#dropClient()
      return
    }
    this.#version += 1
    this.#phase = "offline"
    this.#why = undefined
    this.#dropClient()
  }

  async snapshot(): Promise<StudentGatewaySnapshot> {
    const client = this.#client
    if (this.#phase !== "connected" || !client) {
      return {
        phase: this.#phase,
        healthy: false,
        conversations: [],
        ...(this.#why ? { why: this.#why } : {}),
      }
    }

    const version = this.#version
    let health: HealthResult
    try {
      health = await client.server.health()
    } catch (error) {
      if (isCredentialRevokedError(error) && this.#version === version) {
        this.#markRevoked()
      }
      return {
        phase: this.#phase,
        healthy: false,
        conversations: [],
        ...(this.#why ? { why: this.#why } : {}),
      }
    }

    if (this.#version !== version || this.#phase !== "connected") {
      return {
        phase: this.#phase,
        healthy: false,
        conversations: [],
        ...(this.#why ? { why: this.#why } : {}),
      }
    }

    let listed: ConversationListResult | undefined
    try {
      listed = await client.conversation.list()
    } catch (error) {
      if (isCredentialRevokedError(error)) {
        if (this.#version === version) this.#markRevoked()
        return {
          phase: this.#phase,
          healthy: false,
          conversations: [],
          why: "credential_revoked",
        }
      }
      listed = undefined
    }

    let voiceStatus: VoiceStatus | undefined
    try {
      voiceStatus = await client.voice.status()
    } catch (error) {
      if (isCredentialRevokedError(error)) {
        if (this.#version === version) this.#markRevoked()
        return {
          phase: this.#phase,
          healthy: false,
          conversations: [],
          why: "credential_revoked",
        }
      }
      voiceStatus = undefined
    }

    if (this.#version !== version || this.#phase !== "connected") {
      return {
        phase: this.#phase,
        healthy: false,
        conversations: [],
        ...(this.#why ? { why: this.#why } : {}),
      }
    }

    const conversations: readonly StudentConversationSummary[] = (
      listed?.conversations ?? []
    ).map((summary) => ({
      conversationId: summary.conversationId,
      title: summary.title ?? "Untitled study chat",
      running: summary.running,
      updatedAtMs: summary.updatedAtMs,
      ...(summary.channelId === undefined ? {} : { channelId: summary.channelId }),
    }))

    return {
      phase: "connected",
      healthy: health.ok,
      conversations,
      ...(voiceStatus
        ? { voice: { keySaved: voiceStatus.keySaved, model: voiceStatus.model } }
        : {}),
    }
  }

  #markRevoked(): void {
    this.#version += 1
    this.#phase = "revoked"
    this.#why = "credential_revoked"
    this.#dropClient()
  }

  #dropClient(): void {
    this.#off()
    this.#off = () => {}
    this.#client?.close()
    this.#client = undefined
  }
}

export function createStudentNessaOpener(options?: {
  readonly stage?: Stage
  readonly instance?: string
}): (credential: string) => Promise<StudentGatewayClient> {
  const stage = options?.stage ?? Stage.Dev
  const instance = options?.instance ?? "student-workspace"
  return (credential: string) =>
    NessaClient.connect({
      profile: ConnectionProfile.Product,
      stage,
      role: ClientRole.Surface,
      surface: { kind: SurfaceKind.Cli, instance },
      client: {
        id: "student-workspace",
        version: "1.0.0",
        platform: ClientPlatform.Node,
      },
      auth: { credential },
      config: new NessaClientConfig(),
    })
}

export function createSampleWorkspaceItems(todayIso: string): readonly WorkspaceItem[] {
  const tomorrow = addDaysIsoDate(todayIso, 1)
  const inTwoDays = addDaysIsoDate(todayIso, 2)
  const inFourDays = addDaysIsoDate(todayIso, 4)
  return [
    {
      id: "item-bio-lab",
      title: "Enzyme kinetics lab report draft",
      courseId: "bio-104",
      kind: "lab",
      dueAt: `${inTwoDays}T23:59:00Z`,
      plannedFor: todayIso,
      completed: false,
      source: "Canvas LMS",
      estimatedMinutes: 50,
    },
    {
      id: "item-cs-pset",
      title: "Dijkstra & A* shortest-path problem set",
      courseId: "cs-220",
      kind: "assignment",
      dueAt: `${tomorrow}T23:59:00Z`,
      plannedFor: todayIso,
      completed: false,
      source: "Gradescope",
      estimatedMinutes: 65,
    },
    {
      id: "item-math-exam",
      title: "Multivariable Calculus Midterm II",
      courseId: "math-241",
      kind: "exam",
      dueAt: `${inTwoDays}T09:00:00Z`,
      plannedFor: inTwoDays,
      completed: false,
      timeWindow: "09:00–10:50 · Hall B204",
      source: "Registrar",
      estimatedMinutes: 110,
    },
    {
      id: "item-life-shift",
      title: "Library Circulation Desk Shift",
      courseId: LIFE_ADMIN_COURSE_ID,
      kind: "shift",
      dueAt: `${todayIso}T16:00:00Z`,
      plannedFor: todayIso,
      completed: false,
      timeWindow: "16:00–19:00 · Main Library",
      source: "Campus Work",
      estimatedMinutes: 180,
    },
    {
      id: "item-hist-reading",
      title: "Primary source reader: Bretton Woods transcript",
      courseId: "hist-115",
      kind: "reading",
      dueAt: `${inFourDays}T14:00:00Z`,
      plannedFor: tomorrow,
      completed: false,
      source: "Syllabus",
      estimatedMinutes: 35,
    },
  ]
}

export const DEFAULT_QUIZ_QUESTIONS: readonly QuizQuestion[] = [
  {
    id: "quiz-bio-uncoupler",
    courseId: "bio-104",
    courseCode: "BIO 104",
    topic: "Oxidative phosphorylation uncouplers",
    prompt:
      "Adding 2,4-dinitrophenol (DNP) to actively respiring mitochondria causes oxygen consumption to:",
    choices: [
      "Stop immediately while ATP synthesis increases",
      "Increase while ATP synthesis drops because the proton gradient dissipates as heat",
      "Remain constant because NADH oxidation is coupled directly to ATP synthase",
      "Reverse direction, generating NADH from NAD+ and water",
    ],
    correctIndex: 1,
    explanation:
      "DNP is a protonophore that shuttles H+ across the inner mitochondrial membrane, collapsing the proton-motive force. Electron transport runs faster without back-pressure, raising O2 consumption while ATP synthesis falls.",
    citedSource: {
      label: "BIO 104 · Lecture 6, Slide 14 (Chemiosmotic Coupling)",
      excerpt:
        "Protonophores (DNP) carry H+ across the inner membrane, dissipating Δp as heat: ETC electron flow and O2 uptake accelerate while Complex V ATP yield collapses.",
    },
  },
  {
    id: "quiz-cs-dijkstra",
    courseId: "cs-220",
    courseCode: "CS 220",
    topic: "Dijkstra negative edge invariant",
    prompt:
      "Why can Dijkstra's algorithm return an incorrect shortest path on a graph with negative edge weights?",
    choices: [
      "Binary heaps cannot store negative integers",
      "Settling a vertex assumes path lengths are monotonically non-decreasing as edges are added",
      "Adjacency lists ignore edges whose weight is below zero",
      "Relaxation visits every edge twice instead of once",
    ],
    correctIndex: 1,
    explanation:
      "Dijkstra greedily locks a vertex's shortest distance upon popping it from the priority queue, which only holds when every subsequent edge adds >= 0 cost.",
    citedSource: {
      label: "CS 220 · Week 5 Notes, Theorem 5.2 (Greedy Correctness)",
      excerpt:
        "Invariant: when u is popped with min d[u], any alternative path through unvisited y has d[y] >= d[u]; non-negative weights guarantee extensions cannot drop below d[u].",
    },
  },
  {
    id: "quiz-math-stokes",
    courseId: "math-241",
    courseCode: "MATH 241",
    topic: "Stokes theorem orientation",
    prompt:
      "In Stokes' Theorem, how is the boundary curve orientation determined relative to the surface normal n?",
    choices: [
      "By the left-hand rule along the z-axis",
      "Always counter-clockwise in the xy-projection regardless of normal direction",
      "By the right-hand rule: fingers curl along the boundary while the thumb points along n",
      "Orientation only affects scalar line integrals, not vector circulation",
    ],
    correctIndex: 2,
    explanation:
      "Positive boundary orientation requires walking along ∂S so the surface stays on your left when standing upright in the direction of the chosen unit normal n.",
    citedSource: {
      label: "MATH 241 · Lecture 18, Slide 9 (Stokes Orientation)",
      excerpt:
        "Right-hand convention: point right thumb along outward/upward normal n; curled fingers trace positive orientation of ∂S for ∬_S (∇ × F)·dS = ∮_∂S F·dr.",
    },
  },
]

export function createSampleWeakSpots(nowMs: number): readonly WeakSpot[] {
  return [
    {
      id: "ws-bio-104-proton-gradient",
      courseId: "bio-104",
      courseCode: "BIO 104",
      topic: "Oxidative phosphorylation uncouplers",
      prompt:
        "Why does O2 consumption rise when DNP uncouples the inner mitochondrial membrane?",
      answer:
        "DNP dissipates the H+ gradient as heat, removing back-pressure on Complexes I–IV so NADH oxidation and O2 reduction speed up without ATP production.",
      sourceCitation: "BIO 104 · Lecture 6, Slide 14",
      mistakeCount: 2,
      mastered: false,
      createdAtMs: nowMs - 2 * MS_PER_DAY,
      updatedAtMs: nowMs - MS_PER_DAY,
      masteredAtMs: null,
    },
    {
      id: "ws-math-241-jacobian",
      courseId: "math-241",
      courseCode: "MATH 241",
      topic: "Cylindrical vs spherical Jacobian",
      prompt: "What volume element factor multiplies dr dφ dθ in spherical coordinates?",
      answer:
        "ρ^2 sin(φ) dρ dφ dθ (using φ from the positive z-axis); forgetting sin(φ) over-weights points near the poles.",
      sourceCitation: "MATH 241 · Recitation 7, Problem 3",
      mistakeCount: 1,
      mastered: false,
      createdAtMs: nowMs - MS_PER_DAY,
      updatedAtMs: nowMs - MS_PER_DAY,
      masteredAtMs: null,
    },
  ]
}

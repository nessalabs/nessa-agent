import type { ChordEvent } from "../model/keyboard"
import type { SwipeDirection, SwipeTap, TrailPage } from "./model/page-swipe"

const downloadsEvent = "nessa://browser-downloads"
const permissionEvent = "nessa://browser-permission"
const openTabEvent = "nessa://browser-open-tab"
const inputEvent = "nessa://browser-input"
const repaintedEvent = "nessa://browser-repainted"
const swipeEvent = "nessa://browser-swipe"
const historyEvent = "nessa://browser-history"

const states = ["saving", "saved", "failed", "canceled"] as const

export type DownloadState = (typeof states)[number]

export type DownloadRow = {
  id: string
  name: string
  state: DownloadState
  canOpen: boolean
}

export type PermissionRow = { prompt: string; answer: "allow" | "deny" }

export type Visit = { url: string; title: string }

export type HistoryAnswer = { visits: Visit[]; omitted: number }

export type VisitRow = { id: string; url: string; title: string; at: number }

export type VisitPage = { rows: VisitRow[]; more: boolean }

export type PermissionAsk = {
  key: string
  origin: string
  prompt: string
  request: string
}

type EverydayQuery = Record<string, unknown>

function inApp(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window
}

function text(value: unknown): string | null {
  return typeof value === "string" && value.length > 0 ? value : null
}

export function downloadRow(value: unknown): DownloadRow | null {
  if (!value || typeof value !== "object") return null
  const row = value as Record<string, unknown>
  if (
    !Object.hasOwn(row, "id") ||
    !Object.hasOwn(row, "name") ||
    !Object.hasOwn(row, "state") ||
    !Object.hasOwn(row, "canOpen")
  )
    return null
  const id = text(row.id)
  const name = text(row.name)
  const state = text(row.state)
  if (!id || !name || !state || typeof row.canOpen !== "boolean") return null
  if (!states.includes(state as DownloadState)) return null
  return { id, name, state: state as DownloadState, canOpen: row.canOpen }
}

export function downloadRows(value: unknown): DownloadRow[] {
  if (!Array.isArray(value)) return []
  return value.flatMap((row) => {
    const parsed = downloadRow(row)
    return parsed ? [parsed] : []
  })
}

export function permissionRow(value: unknown): PermissionRow | null {
  if (!value || typeof value !== "object") return null
  const row = value as Record<string, unknown>
  if (!Object.hasOwn(row, "prompt") || !Object.hasOwn(row, "answer")) return null
  const prompt = text(row.prompt)
  const answer = row.answer
  if (!prompt || (answer !== "allow" && answer !== "deny")) return null
  return { prompt, answer }
}

export function visitRow(value: unknown): Visit | null {
  if (!value || typeof value !== "object") return null
  const row = value as Record<string, unknown>
  if (!Object.hasOwn(row, "url") || !Object.hasOwn(row, "title")) return null
  const url = text(row.url)
  if (!url || typeof row.title !== "string") return null
  return { url, title: row.title }
}

function historyAnswer(value: unknown): HistoryAnswer | null {
  if (!value || typeof value !== "object") return null
  const row = value as Record<string, unknown>
  if (row.kind !== "history" || !Array.isArray(row.visits)) return null
  const omitted = typeof row.omitted === "number" && row.omitted >= 0 ? row.omitted : 0
  return {
    visits: row.visits.flatMap((visit) => {
      const parsed = visitRow(visit)
      return parsed ? [parsed] : []
    }),
    omitted,
  }
}

type OutsideApp = {
  readonly answer: (query: EverydayQuery) => unknown
  readonly listen: (name: string, handler: (payload: unknown) => void) => () => void
}

let outside: OutsideApp | null = null

export function answerOutsideApp(host: OutsideApp | null): void {
  outside = host
}

export function noteSampleVisit(url: string, title: string): void {
  if (!inApp()) outside?.answer({ kind: "visit", url, title })
}

async function ask(query: EverydayQuery): Promise<unknown> {
  if (!inApp()) return outside?.answer(query) ?? null
  const { browserEveryday } = await import("../../host/window")
  return browserEveryday(query)
}

export async function loadDownloads(key: string): Promise<DownloadRow[]> {
  const value = await ask({ kind: "downloads", key })
  if (!value || typeof value !== "object") return []
  const row = value as Record<string, unknown>
  if (row.kind !== "downloads") return []
  return downloadRows(row.rows)
}

export async function openDownload(key: string, id: string): Promise<void> {
  await ask({ kind: "openDownload", key, id })
}

export async function revealDownload(key: string, id: string): Promise<void> {
  await ask({ kind: "revealDownload", key, id })
}

export async function clearDownload(key: string, id?: string): Promise<void> {
  await ask({ kind: "clearDownload", key, id })
}

export async function loadPermissions(key: string): Promise<PermissionRow[]> {
  const value = await ask({ kind: "permissions", key, origin: "" })
  if (!value || typeof value !== "object") return []
  const row = value as Record<string, unknown>
  if (row.kind !== "permissions" || !Array.isArray(row.rows)) return []
  return row.rows.flatMap((entry) => {
    const parsed = permissionRow(entry)
    return parsed ? [parsed] : []
  })
}

export async function answerPermission(
  key: string,
  request: string,
  answer: "allow" | "deny",
): Promise<void> {
  await ask({ kind: "answer", key, request, answer })
}

export async function resetPermissions(key: string): Promise<void> {
  await ask({ kind: "reset", key, origin: "" })
}

export async function searchHistory(
  key: string,
  query: string,
): Promise<HistoryAnswer | null> {
  return historyAnswer(await ask({ kind: "search", key, query }))
}

export async function travelHistory(
  key: string,
  direction: SwipeDirection,
): Promise<void> {
  await ask({ kind: "travel", key, direction })
}

export async function loadTrail(
  key: string,
  direction: SwipeDirection,
): Promise<readonly TrailPage[] | null> {
  const value = await ask({ kind: "trail", key, direction })
  if (!value || typeof value !== "object") return null
  const answer = value as Record<string, unknown>
  if (answer.kind !== "trail" || !Array.isArray(answer.rows)) return null
  const pages = answer.rows.map(visitRow)
  return pages.every((page) => page !== null) ? pages : null
}

export async function leapHistory(
  key: string,
  direction: SwipeDirection,
  steps: number,
  url: string,
): Promise<void> {
  await ask({ kind: "leap", key, direction, steps, url })
}

export type SwipeHold = "arrow" | "list"

export async function holdSwipes(key: string, hold: SwipeHold | null): Promise<void> {
  await ask({ kind: "holdSwipes", key, hold })
}

export async function tapTrackpad(key: string, tap: SwipeTap): Promise<void> {
  await ask({ kind: "tap", key, tap })
}

export function historyRow(value: unknown): VisitRow | null {
  if (!value || typeof value !== "object") return null
  const row = value as Record<string, unknown>
  if (
    !Object.hasOwn(row, "id") ||
    !Object.hasOwn(row, "url") ||
    !Object.hasOwn(row, "title") ||
    !Object.hasOwn(row, "at")
  )
    return null
  const id = text(row.id)
  const url = text(row.url)
  if (!id || !url || typeof row.title !== "string") return null
  if (typeof row.at !== "number" || !Number.isFinite(row.at) || row.at < 0) return null
  return { id, url, title: row.title, at: row.at }
}

export async function listHistory(
  query: string,
  before?: string,
): Promise<VisitPage | null> {
  const value = await ask({ kind: "historyList", query, ...(before ? { before } : {}) })
  if (!value || typeof value !== "object") return null
  const answer = value as Record<string, unknown>
  if (answer.kind !== "visits" || !Array.isArray(answer.rows)) return null
  return {
    rows: answer.rows.flatMap((row) => {
      const parsed = historyRow(row)
      return parsed ? [parsed] : []
    }),
    more: answer.more === true,
  }
}

export async function forgetVisit(id: string): Promise<void> {
  await ask({ kind: "forgetVisit", id })
}

export async function clearHistory(): Promise<string | null> {
  const value = await ask({ kind: "clearHistory" })
  if (!value || typeof value !== "object") return null
  const answer = value as Record<string, unknown>
  return answer.kind === "refused" && typeof answer.message === "string"
    ? answer.message
    : null
}

export function listenHistory(handler: () => void): Promise<() => void> {
  return listen(historyEvent, () => handler())
}

export async function showBrowserMenu(key: string): Promise<void> {
  await ask({ kind: "showMenu", key })
}

async function listen(
  name: string,
  handler: (payload: unknown) => void,
): Promise<() => void> {
  if (!inApp()) return outside?.listen(name, handler) ?? (() => undefined)
  const { listenHostEvent } = await import("../../host/window")
  return listenHostEvent(name, handler)
}

export function listenDownloads(
  handler: (event: { private: boolean; rows: DownloadRow[] }) => void,
): Promise<() => void> {
  return listen(downloadsEvent, (payload) => {
    if (!payload || typeof payload !== "object") return
    const row = payload as Record<string, unknown>
    if (typeof row.private !== "boolean") return
    handler({ private: row.private, rows: downloadRows(row.rows) })
  })
}

export function listenPermission(
  handler: (ask: PermissionAsk) => void,
): Promise<() => void> {
  return listen(permissionEvent, (payload) => {
    if (!payload || typeof payload !== "object") return
    const row = payload as Record<string, unknown>
    const key = text(row.key)
    const origin = text(row.origin)
    const prompt = text(row.prompt)
    const request = text(row.request)
    if (key && origin && prompt && request) handler({ key, origin, prompt, request })
  })
}

export interface OpenedPage {
  readonly key: string
  readonly url: string
  readonly private: boolean
  readonly preview: boolean
}

export function openTabFrom(payload: unknown): OpenedPage | null {
  if (!payload || typeof payload !== "object") return null
  const row = payload as Record<string, unknown>
  const key = text(row.key)
  const url = text(row.url)
  if (!key || !url) return null
  return { key, url, private: row.private === true, preview: row.preview === true }
}

export function listenOpenTab(handler: (event: OpenedPage) => void): Promise<() => void> {
  return listen(openTabEvent, (payload) => {
    const event = openTabFrom(payload)
    if (event) handler(event)
  })
}

export interface PageInput {
  readonly key: string
  readonly press: ChordEvent | null
}

export function pageInputFrom(payload: unknown): PageInput | null {
  if (!payload || typeof payload !== "object") return null
  const row = payload as Record<string, unknown>
  const key = text(row.key)
  if (!key) return null
  if (row.press === null) return { key, press: null }
  if (!row.press || typeof row.press !== "object") return null
  const press = row.press as Record<string, unknown>
  const code = text(press.code)
  if (!code) return null
  return {
    key,
    press: {
      code,
      metaKey: press.metaKey === true,
      ctrlKey: press.ctrlKey === true,
      shiftKey: press.shiftKey === true,
      altKey: press.altKey === true,
    },
  }
}

export function listenPageInput(
  handler: (input: PageInput) => void,
): Promise<() => void> {
  return listen(inputEvent, (payload) => {
    const input = pageInputFrom(payload)
    if (input) handler(input)
  })
}

export function listenPageRepaints(handler: (key: string) => void): Promise<() => void> {
  return listen(repaintedEvent, (payload) => {
    if (!payload || typeof payload !== "object") return
    const key = text((payload as Record<string, unknown>).key)
    if (key) handler(key)
  })
}

const fingers = ["began", "moved", "lifted", "cancelled"] as const

export interface SwipeStroke {
  readonly key: string
  readonly fingers: (typeof fingers)[number]
  readonly dx: number
  readonly dy: number
}

export function swipeStrokeFrom(payload: unknown): SwipeStroke | null {
  if (!payload || typeof payload !== "object") return null
  const row = payload as Record<string, unknown>
  const key = text(row.key)
  const phase = fingers.find((each) => each === row.fingers)
  if (!key || !phase) return null
  if (typeof row.dx !== "number" || typeof row.dy !== "number") return null
  if (!Number.isFinite(row.dx) || !Number.isFinite(row.dy)) return null
  return { key, fingers: phase, dx: row.dx, dy: row.dy }
}

export function listenSwipes(
  handler: (stroke: SwipeStroke) => void,
): Promise<() => void> {
  return listen(swipeEvent, (payload) => {
    const stroke = swipeStrokeFrom(payload)
    if (stroke) handler(stroke)
  })
}

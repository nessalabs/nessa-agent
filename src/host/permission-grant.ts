import catalog from "../../protocol/defaults/macos-permissions.json"

export const GRANT_STATUSES = [
  "granted",
  "not-granted",
  "after-reopening",
  "not-applicable",
  "unreadable",
] as const
export type GrantStatus = (typeof GRANT_STATUSES)[number]

export const GUIDE_STAGES = ["waiting", "dragging", "dropped", "granted"] as const
export type GuideStage = (typeof GUIDE_STAGES)[number]

export const GUIDE_TARGETS = ["hidden", "ready", "hot"] as const
export type GuideTarget = (typeof GUIDE_TARGETS)[number]

export const TAKES_EFFECT = ["immediately", "after-relaunch"] as const
export type TakesEffect = (typeof TAKES_EFFECT)[number]

export type Permission = string

export interface PermissionEntry {
  readonly id: Permission
  readonly takesEffect: TakesEffect
  readonly name: string
  readonly granted: string
  readonly holder?: string
}

export function readPermissionCatalog(
  entries: readonly Record<string, unknown>[],
): readonly PermissionEntry[] {
  const seen = new Set<string>()
  return entries.map((entry) => {
    const { id, takesEffect, name, granted, holder } = entry
    if (
      typeof id !== "string" ||
      seen.has(id) ||
      !oneOf(TAKES_EFFECT, takesEffect) ||
      typeof name !== "string" ||
      typeof granted !== "string" ||
      (holder !== undefined && typeof holder !== "string")
    )
      throw new Error(`macos-permissions.json has a bad entry: ${String(id)}`)
    seen.add(id)
    return { id, takesEffect, name, granted, ...(holder ? { holder } : {}) }
  })
}

export const PERMISSION_CATALOG: readonly PermissionEntry[] = readPermissionCatalog(
  catalog.permissions,
)

export const PERMISSIONS: readonly Permission[] = PERMISSION_CATALOG.map(
  (entry) => entry.id,
)

export function permissionEntry(permission: Permission): PermissionEntry | undefined {
  return PERMISSION_CATALOG.find((entry) => entry.id === permission)
}

export const DRAG_FAILURES = [
  "not-guiding",
  "no-app-bundle",
  "no-guide-window",
  "not-applicable",
  "unreadable",
] as const
export type DragFailure = (typeof DRAG_FAILURES)[number]

export interface GuideDragPicture {
  readonly png: string
  readonly width: number
  readonly height: number
  readonly grabX: number
  readonly grabY: number
}

export interface GuideRect {
  readonly x: number
  readonly y: number
  readonly width: number
  readonly height: number
}

export interface GuideView {
  readonly attempt: number
  readonly permission: Permission
  readonly stage: GuideStage
  readonly target: GuideTarget
  readonly card: GuideRect | null
  readonly targetArea: GuideRect | null
}

function oneOf<T extends string>(values: readonly T[], value: unknown): value is T {
  return typeof value === "string" && (values as readonly string[]).includes(value)
}

function parseRect(value: unknown): GuideRect | null | undefined {
  if (value === null) return null
  if (typeof value !== "object" || Array.isArray(value)) return undefined
  const { x, y, width, height } = value as Record<string, unknown>
  if (
    [x, y, width, height].some(
      (part) => typeof part !== "number" || !Number.isFinite(part),
    )
  )
    return undefined
  return {
    x: x as number,
    y: y as number,
    width: width as number,
    height: height as number,
  }
}

export function parseGuideView(value: unknown): GuideView | null {
  if (typeof value !== "object" || value === null || Array.isArray(value)) return null
  const record = value as Record<string, unknown>
  const card = parseRect(record.card)
  const targetArea = parseRect(record.targetArea)
  if (
    typeof record.attempt !== "number" ||
    !Number.isSafeInteger(record.attempt) ||
    !oneOf(PERMISSIONS, record.permission) ||
    !oneOf(GUIDE_STAGES, record.stage) ||
    !oneOf(GUIDE_TARGETS, record.target) ||
    card === undefined ||
    targetArea === undefined
  )
    return null
  return {
    attempt: record.attempt,
    permission: record.permission,
    stage: record.stage,
    target: record.target,
    card,
    targetArea,
  }
}

export interface ShownGuideView {
  readonly revision: number
  readonly view: GuideView | null
}

export function parseShownView(value: unknown): ShownGuideView | null {
  if (typeof value !== "object" || value === null || Array.isArray(value)) return null
  const { revision, view } = value as Record<string, unknown>
  if (typeof revision !== "number" || !Number.isSafeInteger(revision)) return null
  if (view === null) return { revision, view: null }
  const parsed = parseGuideView(view)
  return parsed === null ? null : { revision, view: parsed }
}

export function latestViews(
  handler: (view: GuideView | null) => void,
): (payload: unknown) => void {
  let drawn = -1
  return (payload) => {
    const shown = parseShownView(payload)
    if (shown === null || shown.revision <= drawn) return
    drawn = shown.revision
    handler(shown.view)
  }
}

export function parseGrantStatus(value: unknown): GrantStatus {
  return oneOf(GRANT_STATUSES, value) ? value : "unreadable"
}

export interface GrantOpened {
  readonly status: GrantStatus
  readonly attempt: number | null
}

export function parseGrantOpened(value: unknown): GrantOpened {
  const { status, attempt } = (value ?? {}) as Record<string, unknown>
  return {
    status: parseGrantStatus(status),
    attempt: Number.isSafeInteger(attempt) ? (attempt as number) : null,
  }
}

export function parseDragFailure(value: unknown): DragFailure | null {
  return oneOf(DRAG_FAILURES, value) ? value : null
}

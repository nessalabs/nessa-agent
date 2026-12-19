import {
  PERMISSIONS,
  permissionEntry,
  type GrantStatus,
  type GuideStage,
  type Permission,
} from "../../../host"

export const NEEDED_PERMISSIONS: readonly Permission[] = []

export function offeredPermissions(host: {
  readonly macos: boolean
  readonly guideTrial: boolean
}): readonly Permission[] {
  if (!host.macos) return []
  return host.guideTrial ? PERMISSIONS : NEEDED_PERMISSIONS
}

export function permissionName(permission: Permission): string {
  return permissionEntry(permission)?.name ?? permission
}

export function guideSentence(permission: Permission, stage: GuideStage): string {
  const entry = permissionEntry(permission)
  switch (stage) {
    case "waiting":
      return "Drag Nessa into the list above"
    case "dragging":
      return "Drop it on the list"
    case "dropped":
      return entry?.takesEffect === "after-relaunch"
        ? "Added. macOS may ask to reopen Nessa"
        : "Added. Switch Nessa on if it's off"
    case "granted":
      return entry?.granted ?? "Allowed"
  }
}

export function statusWords(status: GrantStatus): string {
  switch (status) {
    case "granted":
      return "Allowed"
    case "not-granted":
      return "Not allowed"
    case "unreadable":
      return "Unknown"
    case "not-applicable":
      return ""
  }
}

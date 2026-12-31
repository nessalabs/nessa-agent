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

const RIGHT_PERMISSIONS: ReadonlyMap<string, Permission> = new Map([
  ["messages.read.everywhere", "messages"],
])

export function permissionsForRights(rights: readonly string[]): readonly Permission[] {
  const needed = rights.flatMap((right) => RIGHT_PERMISSIONS.get(right) ?? [])
  return [...new Set(needed)]
}

export function permissionHolder(permission: Permission, app: string): string {
  return permissionEntry(permission)?.holder ?? app
}

export function permissionName(permission: Permission): string {
  return permissionEntry(permission)?.name ?? permission
}

export function guideSentence(
  permission: Permission,
  stage: GuideStage,
  app: string,
): string {
  const entry = permissionEntry(permission)
  switch (stage) {
    case "waiting":
      return `Drag ${app} into the list above`
    case "dragging":
      return "Drop it on the list"
    case "dropped":
      return entry?.takesEffect === "after-relaunch"
        ? `Added. Reopen ${app} to finish`
        : `Added. Switch ${app} on if it's off`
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
    case "after-reopening":
      return "Allowed after you reopen Nessa"
    case "unreadable":
      return "Unknown"
    case "not-applicable":
      return ""
  }
}

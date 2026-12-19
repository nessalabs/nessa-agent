import {
  PERMISSIONS,
  type GrantStatus,
  type GuideStage,
  type Permission,
  type TakesEffect,
} from "../../../host"

export const NEEDED_PERMISSIONS: readonly Permission[] = []

export function offeredPermissions(guideTrial: unknown): readonly Permission[] {
  return guideTrial === "on" ? PERMISSIONS : NEEDED_PERMISSIONS
}

export const OFFERED_PERMISSIONS = offeredPermissions(
  import.meta.env.VITE_NESSA_PERMISSION_GUIDE,
)

export const PERMISSION_NAMES: Readonly<Record<Permission, string>> = {
  "screen-recording": "Screen & System Audio Recording",
  accessibility: "Accessibility",
}

const GRANTED_SENTENCES: Readonly<Record<Permission, string>> = {
  "screen-recording": "Nessa can record your screen",
  accessibility: "Nessa can use Accessibility",
}

export function guideSentence(
  permission: Permission,
  stage: GuideStage,
  takesEffect: TakesEffect,
): string {
  switch (stage) {
    case "waiting":
      return "Drag Nessa into the list above"
    case "dragging":
      return "Drop it on the list"
    case "dropped":
      return takesEffect === "after-relaunch"
        ? "Added. macOS may ask to reopen Nessa"
        : "Added. Switch Nessa on if it's off"
    case "granted":
      return GRANTED_SENTENCES[permission]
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

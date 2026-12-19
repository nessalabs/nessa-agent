import type { GrantStatus, GuideStage, Permission, TakesEffect } from "../../../host"

export const NEEDED_PERMISSIONS: readonly Permission[] = []

export const PERMISSION_NAMES: Readonly<Record<Permission, string>> = {
  "screen-recording": "Screen & System Audio Recording",
  accessibility: "Accessibility",
}

export interface GuideWords {
  readonly title: string
  readonly hint: string
}

export function guideWords(
  permission: Permission,
  stage: GuideStage,
  takesEffect: TakesEffect,
): GuideWords {
  switch (stage) {
    case "waiting":
      return {
        title: "Drag Nessa into the list",
        hint: `System Settings › ${PERMISSION_NAMES[permission]}`,
      }
    case "dragging":
      return { title: "Drop it on the list", hint: "Let go inside the highlighted area" }
    case "dropped":
      return takesEffect === "after-relaunch"
        ? { title: "Turn Nessa on", hint: "If macOS asks, choose Quit & Reopen" }
        : { title: "Turn Nessa on", hint: "Switch Nessa on in the list" }
    case "granted":
      return { title: "Allowed", hint: `Nessa can use ${PERMISSION_NAMES[permission]}` }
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

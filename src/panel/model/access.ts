import type { GrantStatus, Permission } from "../../host"

export interface AccessNeed {
  readonly permission: Permission
  readonly label: string
  readonly reason: string
}

export const PANEL_ACCESS: readonly AccessNeed[] = [
  {
    permission: "screen-recording",
    label: "Screen Recording",
    reason: "See what you ask about",
  },
  {
    permission: "accessibility",
    label: "Accessibility",
    reason: "Type and click for you",
  },
  { permission: "microphone", label: "Microphone", reason: "Hear you speak" },
]

export type AccessStatuses = Readonly<Partial<Record<Permission, GrantStatus>>>

export interface AccessState {
  readonly statuses: AccessStatuses
  readonly passed: readonly Permission[]
  readonly isUp: boolean
}

export type AccessEvent =
  | {
      readonly type: "read"
      readonly statuses: AccessStatuses
      readonly isChatBusy: boolean
    }
  | { readonly type: "chat-busy" }
  | { readonly type: "passed" }
  | { readonly type: "asked" }

export const NO_ACCESS_READ: AccessState = { statuses: {}, passed: [], isUp: false }

const missingIn = (statuses: AccessStatuses): readonly Permission[] =>
  Object.keys(statuses).filter(
    (permission) =>
      statuses[permission] === "not-granted" ||
      statuses[permission] === "after-reopening",
  )

export function accessAfter(state: AccessState, event: AccessEvent): AccessState {
  switch (event.type) {
    case "read": {
      const { statuses, isChatBusy } = event
      const passed = state.passed.filter(
        (permission) => statuses[permission] !== "granted",
      )
      const asks = missingIn(statuses).some((permission) => !passed.includes(permission))
      return { statuses, passed, isUp: asks && (state.isUp || !isChatBusy) }
    }
    case "chat-busy":
      return { ...state, isUp: false }
    case "passed":
      return { ...state, passed: missingIn(state.statuses), isUp: false }
    case "asked":
      return { ...state, passed: [], isUp: isAccessMissing(state) }
  }
}

export type AccessRowState = "allowed" | "missing" | "reopen"

export interface AccessRow extends AccessNeed {
  readonly state: AccessRowState
}

export function accessRows(
  needs: readonly AccessNeed[],
  state: AccessState,
): readonly AccessRow[] {
  return needs.flatMap((need): readonly AccessRow[] => {
    switch (state.statuses[need.permission]) {
      case "granted":
        return [{ ...need, state: "allowed" }]
      case "not-granted":
        return [{ ...need, state: "missing" }]
      case "after-reopening":
        return [{ ...need, state: "reopen" }]
      case "not-applicable":
      case "unreadable":
      case undefined:
        return []
    }
  })
}

export function isAccessMissing(state: AccessState): boolean {
  return missingIn(state.statuses).length > 0
}

import type { BrowserAsk } from "./browser-ask"
import type { PublishAsk } from "./publish-ask"

export interface PermissionChoice {
  readonly id: string
  readonly label: string
  readonly effect: "allow" | "deny"
  readonly remembers: boolean
}

export interface PushAsk {
  readonly remote: string
  readonly branch: string
  readonly commits: readonly { readonly id: string; readonly title: string }[]
  readonly more: number
  readonly forced: boolean
}

export interface PermissionOrigin {
  readonly kind: "harness" | "mcpApp"
  readonly server?: string
  readonly tool?: string
}

export interface PermissionDeadline {
  readonly waitMs: number
  readonly dueAtMs: number
  readonly effect: "allow" | "deny"
  readonly reason: string
  readonly stopsTurn: boolean
}

export interface PermissionAsk {
  readonly reviewId: string
  readonly turnId: string
  readonly permissionId: string
  readonly toolId: string
  readonly title: string
  readonly toolName: string
  readonly argumentsJson: string
  readonly options: readonly PermissionChoice[]
  readonly origin: PermissionOrigin
  readonly ask: "tool" | "message"
  readonly browser?: Omit<BrowserAsk, "sites" | "steps" | "tabs"> &
    Partial<Pick<BrowserAsk, "sites" | "steps" | "tabs">>
  readonly publish?: PublishAsk
  readonly push?: PushAsk
  readonly deadline?: PermissionDeadline
}

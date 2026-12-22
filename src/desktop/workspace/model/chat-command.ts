import type { AppViewRef } from "./pane-item"
import type { AppViewEntry } from "./app-view"

export interface ChatReference {
  readonly kind: "chat"
  readonly conversationId: string
}

export interface PickedCommand {
  readonly id: string
  readonly reference: ChatReference
}

export interface ChatCommand {
  readonly id: string
  readonly title: string
  readonly view: AppViewRef
  readonly opens: AppViewEntry["opens"]
}

export interface ChatCommandGroup {
  readonly appId: string
  readonly appName: string
  readonly commands: readonly ChatCommand[]
}

import type { Chord } from "../../model/keyboard"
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

export interface CommandShortcut {
  readonly chord: Chord
  readonly heldBy?: string
}

export interface ChatCommand {
  readonly id: string
  readonly title: string
  readonly view: AppViewRef
  readonly opens: AppViewEntry["opens"]
  readonly button: boolean
  readonly buttonWaits?: true
  readonly shortcut?: CommandShortcut
}

export interface ChatCommandGroup {
  readonly appId: string
  readonly appName: string
  readonly commands: readonly ChatCommand[]
}

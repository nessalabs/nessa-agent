import type {
  ChatCommand,
  ChatCommandGroup,
  ChatReference,
} from "../../workspace/model/chat-command"
import { appName } from "./app-name"
import type { DeclaredView } from "./app-views"

export interface DeclaredCommand {
  readonly id: string
  readonly title: string
  readonly on: readonly ChatReference["kind"][]
  readonly view: string
}

interface HasCommands {
  readonly pluginId: string
  readonly views: readonly DeclaredView[]
  readonly commands: readonly DeclaredCommand[]
}

export interface DeclaredCommandGroup extends Omit<ChatCommandGroup, "commands"> {
  readonly commands: readonly Omit<ChatCommand, "button" | "shortcut">[]
}

export function chatCommandGroups(
  apps: readonly HasCommands[],
): readonly DeclaredCommandGroup[] {
  return apps.flatMap(({ pluginId: appId, views, commands }) => {
    const forChats = commands.flatMap(({ id, title, on, view }) => {
      const page = views.find((each) => each.id === view && each.places.includes("pane"))
      return page && on.includes("session")
        ? [{ id, title, view: { appId, view }, opens: page.opens }]
        : []
    })
    return forChats.length === 0
      ? []
      : [{ appId, appName: appName(appId), commands: forChats }]
  })
}

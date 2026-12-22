import type { ChatCommandGroup, ChatReference } from "../../workspace/model/chat-command"
import { appName } from "./app-name"
import type { DeclaredView } from "./app-views"

export interface DeclaredCommand {
  readonly id: string
  readonly title: string
  readonly on: readonly ChatReference["kind"][]
  readonly view: string
}

interface HasCommands {
  readonly appId: string
  readonly views: readonly DeclaredView[]
  readonly commands: readonly DeclaredCommand[]
}

export function chatCommandGroups(
  apps: readonly HasCommands[],
): readonly ChatCommandGroup[] {
  return apps.flatMap(({ appId, views, commands }) => {
    const forChats = commands.flatMap(({ id, title, on, view }) => {
      const page = views.find((each) => each.id === view && each.places.includes("pane"))
      return page && on.includes("chat")
        ? [{ id, title, view: { appId, view }, opens: page.opens }]
        : []
    })
    return forChats.length === 0
      ? []
      : [{ appId, appName: appName(appId), commands: forChats }]
  })
}

import { appName } from "./app-name"

export type AppChange =
  | "add"
  | "update"
  | "folder"
  | "open"
  | "stop"
  | "pin"
  | "grant"
  | "permission"
  | "uninstall"

export const noAppYet = ""

export interface AppChangeAsked {
  readonly appId: string
  readonly change: AppChange
  readonly digest?: string
}

export interface AppRefusal {
  readonly words: string
  readonly installed: boolean
  readonly gone?: true
}

export interface AppChanges {
  readonly asked: number
  readonly ended: number
  readonly running?: AppChangeAsked & { readonly seq: number }
  readonly refused?: AppChangeAsked & AppRefusal
}

export type AppChangesEvent =
  | ({ readonly type: "ask" } & AppChangeAsked)
  | { readonly type: "ended"; readonly seq: number; readonly refused?: AppRefusal }
  | { readonly type: "dismiss" }
  | { readonly type: "replaced" }

export const noAppChanges: AppChanges = { asked: 0, ended: 0 }

function askedOf({ appId, change, digest }: AppChangeAsked): AppChangeAsked {
  return { appId, change, ...(digest === undefined ? {} : { digest }) }
}

export function appChangesAfter(state: AppChanges, event: AppChangesEvent): AppChanges {
  const { asked, ended, running, refused } = state
  switch (event.type) {
    case "ask": {
      if (running !== undefined) return state
      const seq = asked + 1
      return {
        asked: seq,
        ended,
        running: { seq, ...askedOf(event) },
      }
    }
    case "ended":
      if (running?.seq !== event.seq) return state
      return {
        asked,
        ended: ended + 1,
        ...(event.refused === undefined
          ? {}
          : { refused: { ...askedOf(running), ...event.refused } }),
      }
    case "dismiss":
      if (refused === undefined) return state
      return { asked, ended, ...(running === undefined ? {} : { running }) }
    case "replaced":
      if (running === undefined && refused === undefined) return state
      return { asked, ended: running === undefined ? ended : ended + 1 }
  }
}

export function runningChange(state: AppChanges, appId: string): AppChange | undefined {
  return state.running?.appId === appId ? state.running.change : undefined
}

export function chatsLine(app: {
  readonly conversations?: number
  readonly running?: number
}): string | undefined {
  const kept = app.conversations ?? 0
  if (kept === 0) return undefined
  const words = kept === 1 ? "1 chat" : `${kept} chats`
  return app.running ? `${words}, ${app.running} running` : words
}

const undone: Readonly<Record<AppChange, (name: string) => string>> = {
  add: (name) => `add ${name}`,
  update: (name) => `update ${name}`,
  folder: () => "add the app from its folder",
  open: (name) => `open ${name}`,
  stop: (name) => `stop ${name}`,
  pin: (name) => `change ${name} in the sidebar`,
  grant: (name) => `change what ${name} may do on this computer`,
  permission: (name) => `change what ${name} may do in Nessa`,
  uninstall: (name) => `uninstall ${name}`,
}

export function unseenRefusal(
  { appId, change }: Pick<AppChangeAsked, "appId" | "change">,
  words: string,
) {
  return {
    key: `app:${appId}:${change}`,
    title: `Couldn’t ${undone[change](appName(appId))}`,
    body: words,
  }
}

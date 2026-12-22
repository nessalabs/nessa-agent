export type AppChange = "open" | "stop" | "pin" | "grant" | "uninstall"

export interface AppChanges {
  readonly asked: number
  readonly ended: number
  readonly running?: {
    readonly seq: number
    readonly appId: string
    readonly change: AppChange
  }
  readonly refused?: { readonly appId: string; readonly words: string }
}

export type AppChangesEvent =
  | { readonly type: "ask"; readonly appId: string; readonly change: AppChange }
  | { readonly type: "ended"; readonly seq: number; readonly words?: string }
  | { readonly type: "dismiss" }
  | { readonly type: "replaced" }

export const noAppChanges: AppChanges = { asked: 0, ended: 0 }

export function appChangesAfter(state: AppChanges, event: AppChangesEvent): AppChanges {
  const { asked, ended, running, refused } = state
  switch (event.type) {
    case "ask": {
      if (running !== undefined) return state
      const seq = asked + 1
      return {
        asked: seq,
        ended,
        running: { seq, appId: event.appId, change: event.change },
      }
    }
    case "ended":
      if (running?.seq !== event.seq) return state
      return {
        asked,
        ended: ended + 1,
        ...(event.words === undefined
          ? {}
          : { refused: { appId: running.appId, words: event.words } }),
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

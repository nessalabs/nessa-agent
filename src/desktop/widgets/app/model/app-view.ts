import { closesIn } from "../../model/host-table"
import type { WidgetPlace } from "../../model/widget-state"
import { firstState, frameOn, type Lifecycle } from "./lifecycle"

export const blockedOrigins = 8

export interface AppViewState {
  readonly lifecycle: Lifecycle
  readonly height?: number
  readonly blocked: readonly string[]
  readonly anyBlocked: boolean
  readonly serverGone: boolean
}

export const firstView: AppViewState = {
  lifecycle: firstState,
  blocked: [],
  anyBlocked: false,
  serverGone: false,
}

export const appLines = {
  load: "This app couldn't be loaded",
  serverGone: "This app's server has stopped",
  blocked: "Blocked a connection this app didn't declare",
} as const

export interface AppDraws {
  readonly frame: "hidden" | "shown" | "none"
  readonly waiting: boolean
  readonly line?: { readonly text: string; readonly closes: boolean }
  readonly notices: readonly string[]
}

export function appDraws(place: WidgetPlace, view: AppViewState): AppDraws {
  const { lifecycle } = view
  if (lifecycle.kind === "failed")
    return {
      frame: "none",
      waiting: false,
      line: {
        text: lifecycle.reason === "server-gone" ? appLines.serverGone : appLines.load,
        closes: closesIn(place),
      },
      notices: [],
    }
  const live = lifecycle.kind === "live" || lifecycle.kind === "ending"
  const notices = [
    ...(view.serverGone ? [appLines.serverGone] : []),
    ...(view.anyBlocked
      ? [
          view.blocked.length > 0
            ? `${appLines.blocked}: ${view.blocked.join(", ")}`
            : appLines.blocked,
        ]
      : []),
  ]
  return {
    frame: !frameOn(lifecycle) ? "none" : live ? "shown" : "hidden",
    waiting: !live && lifecycle.kind !== "gone",
    notices,
  }
}

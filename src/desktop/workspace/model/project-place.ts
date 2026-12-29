import type { CloudKind } from "./cloud-box"
import { LOCAL_GATEWAY_ID } from "./gateway-id"

export type Place = "here" | "cloud"

export type PlaceStep = "signIn" | "box" | "reach" | "twin" | "commit"

export interface WorkingElsewhere {
  readonly place: string
  readonly count: number
}

export type PlaceFailure =
  | "signIn"
  | "locked"
  | "notConnected"
  | "cloud"
  | "box"
  | "unreachable"
  | "twin"
  | "tooLarge"
  | "changed"
  | "refused"
  | "lost"

export function placeFailureWords(cause: PlaceFailure, cloud = "your cloud"): string {
  const words: Record<PlaceFailure, string> = {
    signIn: `Sign-in to ${cloud} didn’t finish.`,
    notConnected: `${cloud} isn’t connected. Connect it in Settings › Accounts first.`,
    cloud: `Nessa couldn’t connect to ${cloud}.`,
    locked: "Your saved sign-ins are locked. Unlock them first.",
    box: `Your cloud box couldn’t be set up on ${cloud}.`,
    unreachable: "Your cloud box didn’t answer.",
    twin: "Your cloud box couldn’t take the project.",
    tooLarge: "This project’s folder is too big to copy to your cloud box.",
    changed: "Where it runs changed elsewhere.",
    refused: "That cloud box isn’t yours any more.",
    lost: "Nessa didn’t answer.",
  }
  return words[cause]
}

export type PlaceSwitch =
  | { readonly phase: "settled"; readonly v: number }
  | {
      readonly phase: "confirming"
      readonly v: number
      readonly target: Place
      readonly working: readonly WorkingElsewhere[]
    }
  | {
      readonly phase: "moving"
      readonly v: number
      readonly target: Place
      readonly step: Exclude<PlaceStep, "commit">
      readonly cloud?: CloudKind
    }
  | {
      readonly phase: "committing"
      readonly v: number
      readonly target: Place
      readonly cloud?: CloudKind
      readonly queued?: Place
    }
  | {
      readonly phase: "failed"
      readonly v: number
      readonly target: Place
      readonly cause: PlaceFailure
      readonly cloud?: CloudKind
      readonly said?: string
      readonly boxMayBeLeft?: boolean
    }

export const settledPlace: PlaceSwitch = { phase: "settled", v: 0 }

export interface PlaceEffect {
  readonly step: PlaceStep
  readonly v: number
  readonly target: Place
  readonly cloud?: CloudKind
}

export type PlaceEvent =
  | {
      readonly kind: "pick"
      readonly target: Place
      readonly home: Place
      readonly working: readonly WorkingElsewhere[]
    }
  | { readonly kind: "confirm" }
  | { readonly kind: "cancel" }
  | { readonly kind: "retry" }
  | {
      readonly kind: "done"
      readonly v: number
      readonly step: Exclude<PlaceStep, "commit">
      readonly cloud?: CloudKind
    }
  | {
      readonly kind: "failed"
      readonly v: number
      readonly step: Exclude<PlaceStep, "commit">
      readonly cause: PlaceFailure
      readonly cloud?: CloudKind
      readonly said?: string
      readonly boxMayBeLeft?: boolean
    }
  | {
      readonly kind: "committed"
      readonly v: number
      readonly outcome: "ok" | "changed" | "refused" | "lost"
      readonly home: Place | undefined
      readonly said?: string
    }

export interface PlaceTransition {
  readonly state: PlaceSwitch
  readonly effect?: PlaceEffect
}

const firstStep = (target: Place): PlaceStep => (target === "here" ? "commit" : "signIn")

export const shortStepWords = {
  signIn: "Waiting for sign-in…",
  box: "Setting up…",
  reach: "Starting…",
  twin: "Getting the project ready…",
} as const satisfies Record<Exclude<PlaceStep, "commit">, string>

export type PlaceRoute = Readonly<Record<Exclude<PlaceStep, "commit">, PlaceStep>>

const projectRoute: PlaceRoute = {
  signIn: "box",
  box: "reach",
  reach: "twin",
  twin: "commit",
}

export const chatRoute: PlaceRoute = { ...projectRoute, reach: "commit" }

function begin(target: Place, v: number): PlaceTransition {
  const step = firstStep(target)
  return {
    state:
      step === "commit"
        ? { phase: "committing", v, target }
        : { phase: "moving", v, target, step },
    effect: { step, v, target },
  }
}

const on = (cloud: CloudKind | undefined) => (cloud === undefined ? {} : { cloud })

const unchanged = (state: PlaceSwitch): PlaceTransition => ({ state })

export function placeTransition(
  state: PlaceSwitch,
  event: PlaceEvent,
  route: PlaceRoute = projectRoute,
): PlaceTransition {
  switch (event.kind) {
    case "pick": {
      if (state.phase === "committing")
        return unchanged({
          ...state,
          queued: event.target === state.target ? undefined : event.target,
        })
      if (event.target === event.home)
        return unchanged({ phase: "settled", v: state.v + 1 })
      if (event.working.length > 0)
        return unchanged({
          phase: "confirming",
          v: state.v + 1,
          target: event.target,
          working: event.working,
        })
      return begin(event.target, state.v + 1)
    }
    case "confirm":
      return state.phase === "confirming"
        ? begin(state.target, state.v)
        : unchanged(state)
    case "cancel":
      return state.phase === "confirming"
        ? unchanged({ phase: "settled", v: state.v + 1 })
        : unchanged(state)
    case "retry":
      return state.phase === "failed"
        ? begin(state.target, state.v + 1)
        : unchanged(state)
    case "done": {
      if (state.phase !== "moving" || state.v !== event.v || state.step !== event.step)
        return unchanged(state)
      const step = route[event.step]
      const cloud = on(state.cloud ?? event.cloud)
      const { v, target } = state
      return {
        state:
          step === "commit"
            ? { phase: "committing", v, target, ...cloud }
            : { phase: "moving", v, target, step, ...cloud },
        effect: { step, v, target, ...cloud },
      }
    }
    case "failed":
      if (state.phase !== "moving" || state.v !== event.v || state.step !== event.step)
        return unchanged(state)
      return unchanged({
        phase: "failed",
        v: state.v,
        target: state.target,
        cause: event.cause,
        ...on(state.cloud ?? event.cloud),
        ...(event.said === undefined ? {} : { said: event.said }),
        ...(event.boxMayBeLeft ? { boxMayBeLeft: true } : {}),
      })
    case "committed": {
      if (state.phase !== "committing") return unchanged(state)
      if (state.queued !== undefined)
        return state.queued === event.home
          ? unchanged({ phase: "settled", v: state.v + 1 })
          : begin(state.queued, state.v + 1)
      if (event.v !== state.v) return unchanged(state)
      if (event.outcome === "ok") return unchanged({ phase: "settled", v: state.v })
      return unchanged({
        phase: "failed",
        v: state.v,
        target: state.target,
        cause: event.outcome,
        ...on(state.cloud),
        ...(event.said === undefined ? {} : { said: event.said }),
        ...(state.target === "cloud" ? { boxMayBeLeft: true } : {}),
      })
    }
  }
}

export function shownPlace(state: PlaceSwitch, home: Place): Place {
  return state.phase === "moving" || state.phase === "committing" ? state.target : home
}

export function workingElsewhere(
  sessions: Iterable<{
    readonly channelId: string
    readonly status: string
    readonly gatewayId?: string
  }>,
  project: string,
  target: Place,
  nameOf: (gatewayId: string) => string,
): readonly WorkingElsewhere[] {
  const counts = new Map<string, number>()
  for (const session of sessions) {
    if (session.channelId !== project || session.status === "idle") continue
    const gatewayId = session.gatewayId ?? LOCAL_GATEWAY_ID
    if ((gatewayId === LOCAL_GATEWAY_ID) === (target === "here")) continue
    const place = nameOf(gatewayId)
    counts.set(place, (counts.get(place) ?? 0) + 1)
  }
  return [...counts].map(([place, count]) => ({ place, count }))
}

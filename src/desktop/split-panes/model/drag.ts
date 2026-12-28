import {
  aimAt,
  headingWindow,
  inReach,
  type Aim,
  type Carried,
  type PointerSample,
  type Targets,
} from "./drop"

export const liftDistance = 4

export const primaryAlone = 1

export type DragPhase<Made = unknown> =
  | { readonly kind: "idle" }
  | {
      readonly kind: "pressed"
      readonly carried: Carried
      readonly pointerId: number
      readonly from: PointerSample
      readonly made: Made | null
    }
  | {
      readonly kind: "carrying"
      readonly carried: Carried
      readonly pointerId: number
      readonly from: PointerSample
      readonly path: readonly PointerSample[]
      readonly aim: Aim | null
      readonly made: Made
    }
  | {
      readonly kind: "dropping"
      readonly carried: Carried
      readonly aim: Aim
      readonly made: Made
    }
  | {
      readonly kind: "cancelling"
      readonly carried: Carried
      readonly made: Made
      readonly how: "home" | "at-once"
    }

export type DragEvent<Made = unknown> =
  | {
      readonly kind: "press"
      readonly carried: Carried
      readonly pointerId: number
      readonly at: PointerSample
    }
  | { readonly kind: "ready"; readonly made: Made }
  | {
      readonly kind: "move"
      readonly pointerId: number
      readonly buttons: number
      readonly at: PointerSample
      readonly targets: Targets | null
    }
  | { readonly kind: "still"; readonly t: number; readonly targets: Targets | null }
  | {
      readonly kind: "release"
      readonly pointerId: number
      readonly at: PointerSample
      readonly targets: Targets | null
      readonly shown: Aim | null
    }
  | { readonly kind: "escape" }
  | { readonly kind: "lost" }
  | { readonly kind: "changed" }
  | { readonly kind: "landed"; readonly made: Made }

export const idle: DragPhase<never> = { kind: "idle" }

export function ownsDragResources<Made>(phase: DragPhase<Made>, made: Made): boolean {
  return phase.kind !== "idle" && phase.made === made
}

export const sameAim = (a: Aim | null, b: Aim | null) =>
  a?.target === b?.target && a?.zone === b?.zone

const kept = headingWindow

const along = (path: readonly PointerSample[], at: PointerSample) => {
  const recent = path.filter((sample) => at.t - sample.t <= kept)
  const previous = path.at(-1)
  return [...(recent.length > 0 ? recent : previous ? [previous] : []), at]
}

export function stepDrag<Made>(
  phase: DragPhase<Made>,
  event: DragEvent<Made>,
): DragPhase<Made> {
  switch (phase.kind) {
    case "idle":
      return event.kind === "press"
        ? {
            kind: "pressed",
            carried: event.carried,
            pointerId: event.pointerId,
            from: event.at,
            made: null,
          }
        : phase
    case "pressed":
      switch (event.kind) {
        case "ready":
          return phase.made === null ? { ...phase, made: event.made } : phase
        case "move": {
          if (event.pointerId !== phase.pointerId) return phase
          if (event.buttons !== primaryAlone) return idle
          if (phase.made === null) return phase
          const { x, y } = phase.from
          if (Math.hypot(event.at.x - x, event.at.y - y) < liftDistance) return phase
          return {
            kind: "carrying",
            carried: phase.carried,
            pointerId: phase.pointerId,
            from: phase.from,
            path: [event.at],
            aim: null,
            made: phase.made,
          }
        }
        case "release":
          return event.pointerId === phase.pointerId ? idle : phase
        case "escape":
        case "lost":
        case "changed":
          return idle
        default:
          return phase
      }
    case "carrying":
      switch (event.kind) {
        case "move": {
          if (event.pointerId !== phase.pointerId) return phase
          if (event.buttons !== primaryAlone)
            return {
              kind: "cancelling",
              how: "home",
              carried: phase.carried,
              made: phase.made,
            }
          const last = phase.path.at(-1)
          if (last && last.x === event.at.x && last.y === event.at.y) return phase
          const path = along(phase.path, event.at)
          return {
            ...phase,
            path,
            aim: aimAt(path, event.at.t, phase.aim, event.targets, phase.from),
          }
        }
        case "still": {
          const aim = aimAt(phase.path, event.t, phase.aim, event.targets, phase.from)
          return sameAim(aim, phase.aim) && aim?.within === phase.aim?.within
            ? phase
            : { ...phase, aim }
        }
        case "release":
          if (event.pointerId !== phase.pointerId) return phase
          return event.shown && inReach(event.at, event.targets)
            ? {
                kind: "dropping",
                carried: phase.carried,
                aim: event.shown,
                made: phase.made,
              }
            : {
                kind: "cancelling",
                how: "home",
                carried: phase.carried,
                made: phase.made,
              }
        case "escape":
        case "lost":
          return {
            kind: "cancelling",
            how: "home",
            carried: phase.carried,
            made: phase.made,
          }
        case "changed":
          return {
            kind: "cancelling",
            how: "at-once",
            carried: phase.carried,
            made: phase.made,
          }
        default:
          return phase
      }
    case "cancelling":
      if (event.kind === "changed" && phase.how === "home")
        return { ...phase, how: "at-once" }
      return event.kind === "landed" && ownsDragResources(phase, event.made)
        ? idle
        : phase
    case "dropping":
      return event.kind === "landed" && ownsDragResources(phase, event.made)
        ? idle
        : phase
  }
}

export interface Size {
  readonly width: number
  readonly height: number
}

export const copyShape = (own: Size, slot: Size | null): Size =>
  slot ? { width: slot.width, height: slot.height } : own

const modifiers: ReadonlySet<string> = new Set([
  "Shift",
  "Control",
  "Alt",
  "Meta",
  "CapsLock",
  "Fn",
  "OS",
])

export function keyToDrag(
  key: string,
): { readonly kind: "escape" } | { readonly kind: "changed" } | null {
  if (key === "Escape") return { kind: "escape" }
  return modifiers.has(key) ? null : { kind: "changed" }
}

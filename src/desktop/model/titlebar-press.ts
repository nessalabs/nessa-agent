export const WINDOW_MOVES_AFTER = 3

export type Holds = "nothing" | "drag" | "press"

export interface Point {
  readonly x: number
  readonly y: number
}

export type TitlebarPress =
  | { readonly kind: "idle" }
  | {
      readonly kind: "held"
      readonly from: Point
      readonly moves: boolean
      readonly second: boolean
    }

export type TitlebarEvent =
  | {
      readonly type: "press"
      readonly at: Point
      readonly clicks: number
      readonly holds: Holds
    }
  | { readonly type: "move"; readonly at: Point; readonly held: boolean }
  | { readonly type: "release"; readonly at: Point }

export type WindowAct = "move" | "zoom"

export const noPress: TitlebarPress = { kind: "idle" }

export const SCROLLBAR_WIDTH = 16

export interface PressedOn {
  readonly control: boolean
  readonly carried: boolean
  readonly scrollEnds: readonly number[]
}

export function holdsOf(on: PressedOn, x: number): Holds {
  if (on.control || on.scrollEnds.some((end) => x >= end - SCROLLBAR_WIDTH && x <= end))
    return "press"
  return on.carried ? "drag" : "nothing"
}

const strayed = (from: Point, at: Point) =>
  Math.hypot(at.x - from.x, at.y - from.y) >= WINDOW_MOVES_AFTER

export function stepTitlebarPress(
  state: TitlebarPress,
  event: TitlebarEvent,
): { readonly state: TitlebarPress; readonly act?: WindowAct } {
  switch (event.type) {
    case "press":
      return event.holds === "press"
        ? { state: noPress }
        : {
            state: {
              kind: "held",
              from: event.at,
              moves: event.holds === "nothing",
              second: event.clicks === 2,
            },
          }
    case "move":
      if (state.kind === "idle") return { state }
      if (!event.held) return { state: noPress }
      if (!strayed(state.from, event.at)) return { state }
      return state.moves ? { state: noPress, act: "move" } : { state: noPress }
    case "release":
      return state.kind === "held" && state.second && !strayed(state.from, event.at)
        ? { state: noPress, act: "zoom" }
        : { state: noPress }
  }
}

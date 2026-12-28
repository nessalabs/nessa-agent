export interface EdgePeek {
  readonly shown: boolean
  readonly pending: "reveal" | "hide" | "handoff" | null
  readonly handedOff: boolean
  readonly pressed: boolean
  readonly inside: boolean
}

export type EdgePeekEvent =
  | "enter"
  | "leave"
  | "press"
  | "release"
  | "reveal-due"
  | "hide-due"
  | "dock"
  | "handoff-due"
  | "dismiss"

export const edgePeekHidden: EdgePeek = {
  shown: false,
  pending: null,
  handedOff: false,
  pressed: false,
  inside: false,
}

function arrive(state: EdgePeek, inside: boolean): EdgePeek {
  if (inside)
    return state.shown
      ? { ...state, inside, pending: null, handedOff: false }
      : { ...state, inside, pending: "reveal", handedOff: false }
  return state.shown
    ? { ...state, inside, pending: "hide" }
    : { ...state, inside, pending: null, handedOff: false }
}

export function stepEdgePeek(state: EdgePeek, event: EdgePeekEvent): EdgePeek {
  switch (event) {
    case "enter":
    case "leave": {
      const inside = event === "enter"
      if (state.pressed || state.pending === "handoff")
        return state.inside === inside ? state : { ...state, inside }
      return arrive(state, inside)
    }
    case "press":
      if (state.pressed) return state
      return {
        ...state,
        pressed: true,
        pending: state.pending === "handoff" ? "handoff" : null,
      }
    case "release":
      if (!state.pressed) return state
      if (state.pending === "handoff") return { ...state, pressed: false }
      return arrive({ ...state, pressed: false }, state.inside)
    case "reveal-due":
      return state.pending === "reveal" ? { ...state, shown: true, pending: null } : state
    case "hide-due":
      return state.pending === "hide"
        ? { ...state, shown: false, pending: null, handedOff: false }
        : state
    case "dock":
      return state.shown
        ? { ...state, pending: "handoff" }
        : { ...state, shown: false, pending: null, handedOff: false }
    case "handoff-due":
      return state.pending === "handoff"
        ? { ...state, shown: false, pending: null, handedOff: true }
        : state
    case "dismiss":
      return { ...state, shown: false, pending: null, handedOff: false }
  }
}

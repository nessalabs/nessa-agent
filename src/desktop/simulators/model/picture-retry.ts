const waits = [1_000, 2_000, 4_000] as const
const steadyMs = 10_000

export interface PictureState {
  readonly round: number
  readonly failures: number
  readonly is: "opening" | "shown" | "waiting" | "lost" | "denied"
}

export type PictureEvent =
  | { readonly type: "drawn" }
  | {
      readonly type: "ended"
      readonly why: "lost" | "denied"
      readonly shownMs: number
    }
  | { readonly type: "open" }
  | { readonly type: "again" }

export const newPicture: PictureState = { round: 0, failures: 0, is: "opening" }

export const waitOf = ({ failures }: PictureState) => waits[failures - 1] ?? 0

export function pictureState(state: PictureState, event: PictureEvent): PictureState {
  const { round, failures } = state
  switch (event.type) {
    case "drawn":
      return state.is === "opening" ? { round, failures, is: "shown" } : state
    case "open":
      return state.is === "waiting"
        ? { round: round + 1, failures, is: "opening" }
        : state
    case "again":
      return { round: round + 1, failures: 0, is: "opening" }
    case "ended": {
      if (event.why === "denied") return { ...state, is: "denied" }
      const before = event.shownMs >= steadyMs ? 0 : failures
      return before < waits.length
        ? { round, failures: before + 1, is: "waiting" }
        : { ...state, is: "lost" }
    }
  }
}

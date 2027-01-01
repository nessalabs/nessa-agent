export type SharePhase = "none" | "opening" | "open" | "reconnecting"

export interface ShareState {
  readonly phase: SharePhase
  readonly epoch: number
  readonly holders: readonly string[]
}

export type ShareEvent =
  | { readonly type: "want"; readonly holder: string }
  | { readonly type: "release"; readonly holder: string }
  | { readonly type: "opened"; readonly epoch: number }
  | {
      readonly type: "refused"
      readonly epoch: number
      readonly ended: boolean
      readonly allowsNothing?: boolean
    }
  | { readonly type: "dropped"; readonly epoch: number }
  | { readonly type: "closed"; readonly epoch: number; readonly revoked: boolean }

export type ShareNews =
  | { readonly type: "sessionOpened" }
  | { readonly type: "sessionDropped" }
  | {
      readonly type: "sessionRefused"
      readonly ended: boolean
      readonly revoked: boolean
      readonly allowsNothing?: boolean
    }
  | {
      readonly type: "sessionClosed"
      readonly ended: boolean
      readonly revoked: boolean
    }

export type ShareEffect =
  | { readonly kind: "open"; readonly epoch: number }
  | { readonly kind: "close"; readonly epoch: number }
  | { readonly kind: "tell"; readonly holder: string; readonly news: ShareNews }

export const unsharedSession: ShareState = { phase: "none", epoch: 0, holders: [] }

export function issueEnds(code: string | undefined): boolean {
  return code === "plugin_not_installed"
}

export function issueAllowsNothing(code: string | undefined): boolean {
  return code === "plugin_requests_nothing"
}

function tellAll(holders: readonly string[], news: ShareNews): ShareEffect[] {
  return holders.map((holder) => ({ kind: "tell", holder, news }))
}

export function shareStep(
  state: ShareState,
  event: ShareEvent,
): readonly [ShareState, readonly ShareEffect[]] {
  switch (event.type) {
    case "want": {
      if (state.holders.includes(event.holder)) return [state, []]
      const holders = [...state.holders, event.holder]
      if (state.phase === "none") {
        const epoch = state.epoch + 1
        return [{ phase: "opening", epoch, holders }, [{ kind: "open", epoch }]]
      }
      if (state.phase !== "open") return [{ ...state, holders }, []]
      return [
        { ...state, holders },
        [{ kind: "tell", holder: event.holder, news: { type: "sessionOpened" } }],
      ]
    }
    case "release": {
      if (!state.holders.includes(event.holder)) return [state, []]
      const holders = state.holders.filter((holder) => holder !== event.holder)
      if (holders.length === 0 && state.phase !== "opening" && state.phase !== "none") {
        return [
          { ...state, phase: "none", holders },
          [{ kind: "close", epoch: state.epoch }],
        ]
      }
      return [{ ...state, holders }, []]
    }
    case "opened": {
      if (event.epoch !== state.epoch) return [state, []]
      if (state.phase !== "opening" && state.phase !== "reconnecting") return [state, []]
      if (state.holders.length === 0) {
        return [{ ...state, phase: "none" }, [{ kind: "close", epoch: state.epoch }]]
      }
      return [
        { ...state, phase: "open" },
        tellAll(state.holders, { type: "sessionOpened" }),
      ]
    }
    case "refused": {
      if (event.epoch !== state.epoch || state.phase !== "opening") return [state, []]
      return [
        { ...state, phase: "none", holders: [] },
        tellAll(state.holders, {
          type: "sessionRefused",
          ended: event.ended,
          revoked: false,
          ...(event.allowsNothing ? { allowsNothing: true } : {}),
        }),
      ]
    }
    case "dropped": {
      if (event.epoch !== state.epoch || state.phase !== "open") return [state, []]
      return [
        { ...state, phase: "reconnecting" },
        tellAll(state.holders, { type: "sessionDropped" }),
      ]
    }
    case "closed": {
      if (event.epoch !== state.epoch || state.phase === "none") return [state, []]
      if (state.phase !== "open") {
        return [
          { ...state, phase: "none", holders: [] },
          tellAll(state.holders, {
            type: "sessionRefused",
            ended: false,
            revoked: event.revoked,
          }),
        ]
      }
      return [
        { ...state, phase: "none", holders: [] },
        tellAll(state.holders, {
          type: "sessionClosed",
          ended: false,
          revoked: event.revoked,
        }),
      ]
    }
  }
}

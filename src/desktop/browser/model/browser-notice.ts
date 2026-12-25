export type BrowserNotice =
  | { readonly kind: "none" }
  | { readonly kind: "said"; readonly message: string }
  | { readonly kind: "passkey" }

export type BrowserNoticeState = {
  readonly shown: BrowserNotice
  readonly newFor: number
  readonly asksTold: number | null
}

export type BrowserNoticeEvent =
  | { readonly kind: "said"; readonly message: string }
  | { readonly kind: "passkeyAsked"; readonly asks: number }
  | {
      readonly kind: "read"
      readonly moved: boolean
      readonly asks: number | undefined
    }
  | { readonly kind: "closed" }
  | { readonly kind: "left" }
  | { readonly kind: "viewMade" }
  | { readonly kind: "viewHanded" }

const none: BrowserNotice = { kind: "none" }
const passkey: BrowserNotice = { kind: "passkey" }

export const readsBehind = 2

export const noNotice: BrowserNoticeState = { shown: none, newFor: 0, asksTold: null }

export function firstNotice(message: string): BrowserNoticeState {
  return message ? { ...noNotice, shown: { kind: "said", message } } : noNotice
}

function readPlace(state: BrowserNoticeState, moved: boolean): BrowserNoticeState {
  if (state.newFor > 0) return { ...state, newFor: state.newFor - 1 }
  return moved && state.shown.kind !== "none" ? { ...state, shown: none } : state
}

function readAsks(
  state: BrowserNoticeState,
  asks: number | undefined,
): BrowserNoticeState {
  if (asks === undefined) return state
  if (state.asksTold === null) return { ...state, asksTold: asks }
  return asks > state.asksTold
    ? { shown: passkey, newFor: readsBehind, asksTold: asks }
    : state
}

export function stepNotice(
  state: BrowserNoticeState,
  event: BrowserNoticeEvent,
): BrowserNoticeState {
  switch (event.kind) {
    case "said":
      return {
        ...state,
        shown: { kind: "said", message: event.message },
        newFor: readsBehind,
      }
    case "passkeyAsked":
      return event.asks > (state.asksTold ?? 0)
        ? { shown: passkey, newFor: readsBehind, asksTold: event.asks }
        : state
    case "read":
      return readAsks(readPlace(state, event.moved), event.asks)
    case "closed":
    case "left":
      return state.shown.kind === "none" ? state : { ...state, shown: none, newFor: 0 }
    case "viewMade":
      return state.asksTold === 0 ? state : { ...state, asksTold: 0 }
    case "viewHanded":
      return noNotice
  }
}

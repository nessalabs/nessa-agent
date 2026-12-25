export type BrowserNotice =
  | { readonly kind: "none" }
  | { readonly kind: "said"; readonly message: string }
  | { readonly kind: "passkey" }

export type BrowserNoticeState = {
  readonly shown: BrowserNotice
  readonly passkeyTold: boolean
}

export type BrowserNoticeEvent =
  | { readonly kind: "said"; readonly message: string }
  | { readonly kind: "passkeyAsked" }
  | { readonly kind: "passkeyRead" }
  | { readonly kind: "closed" }
  | { readonly kind: "moved" }

const none: BrowserNotice = { kind: "none" }
const passkey: BrowserNotice = { kind: "passkey" }

export const noNotice: BrowserNoticeState = { shown: none, passkeyTold: false }

export function firstNotice(message: string): BrowserNoticeState {
  return message ? { shown: { kind: "said", message }, passkeyTold: false } : noNotice
}

export function stepNotice(
  state: BrowserNoticeState,
  event: BrowserNoticeEvent,
): BrowserNoticeState {
  switch (event.kind) {
    case "said":
      return state.shown.kind === "said" && state.shown.message === event.message
        ? state
        : { ...state, shown: { kind: "said", message: event.message } }
    case "passkeyRead":
      return state.passkeyTold ? state : { shown: passkey, passkeyTold: true }
    case "passkeyAsked":
      return state.shown.kind === "passkey"
        ? state
        : { shown: passkey, passkeyTold: true }
    case "closed":
      return state.shown.kind === "none" ? state : { ...state, shown: none }
    case "moved":
      return state.shown.kind === "none" && !state.passkeyTold ? state : noNotice
  }
}

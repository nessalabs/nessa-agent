export type BrowserNotice =
  | { readonly kind: "none" }
  | { readonly kind: "said"; readonly message: string }
  | { readonly kind: "passkey" }

export type BrowserNoticeState = {
  readonly shown: BrowserNotice
  readonly page: string | null
  readonly asksTold: number | null
}

export type BrowserNoticeEvent =
  | { readonly kind: "said"; readonly message: string; readonly page?: string | null }
  | { readonly kind: "passkeyAsked"; readonly asks: number; readonly page: string }
  | { readonly kind: "passkeyRead"; readonly asks: number; readonly page: string }
  | { readonly kind: "closed" }
  | { readonly kind: "moved"; readonly page: string | null }
  | { readonly kind: "viewMade" }
  | { readonly kind: "viewHanded" }

const none: BrowserNotice = { kind: "none" }
const passkey: BrowserNotice = { kind: "passkey" }

export const noNotice: BrowserNoticeState = { shown: none, page: null, asksTold: null }

export function firstNotice(message: string): BrowserNoticeState {
  return message ? { ...noNotice, shown: { kind: "said", message } } : noNotice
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
        page: event.page ?? null,
      }
    case "passkeyRead":
      if (state.asksTold === null) return { ...state, asksTold: event.asks }
      return event.asks > state.asksTold
        ? { shown: passkey, page: event.page, asksTold: event.asks }
        : state
    case "passkeyAsked":
      return event.asks > (state.asksTold ?? 0)
        ? { shown: passkey, page: event.page, asksTold: event.asks }
        : state
    case "closed":
      return state.shown.kind === "none" ? state : { ...state, shown: none, page: null }
    case "moved":
      if (state.shown.kind === "none") return state
      return event.page !== null && state.page === event.page
        ? state
        : { ...state, shown: none, page: null }
    case "viewMade":
      return state.asksTold === 0 ? state : { ...state, asksTold: 0 }
    case "viewHanded":
      return noNotice
  }
}

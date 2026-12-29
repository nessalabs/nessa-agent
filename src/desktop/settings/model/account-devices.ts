import { sentences, noticeText } from "./linked-device-words"
import type { Failure, Outcome } from "./linked-devices"

export type AccountDevices = "ask" | "always"

export interface AccountDevicesState {
  readonly saved: AccountDevices | null
  readonly saving: AccountDevices | null
  readonly failure: Failure | null
  readonly unread: Failure | null
}

export type AccountDevicesEvent =
  | { readonly type: "choose"; readonly devices: AccountDevices }
  | { readonly type: "read"; readonly outcome: Outcome<AccountDevices> }
  | { readonly type: "answered"; readonly outcome: Outcome<AccountDevices> }

export const initialAccountDevices: AccountDevicesState = {
  saved: null,
  saving: null,
  failure: null,
  unread: null,
}

export function accountDevicesReducer(
  state: AccountDevicesState,
  event: AccountDevicesEvent,
): AccountDevicesState {
  switch (event.type) {
    case "choose":
      return state.saved === null || state.saving !== null
        ? state
        : { ...state, saving: event.devices, failure: null }
    case "read":
      if (!event.outcome.ok) return { ...state, unread: event.outcome.failure }
      return state.saving === null
        ? { ...state, saved: event.outcome.value, unread: null }
        : state
    case "answered":
      return event.outcome.ok
        ? { ...initialAccountDevices, saved: event.outcome.value }
        : { ...state, saving: null, failure: event.outcome.failure }
  }
}

export function accountDevicesDetail(state: AccountDevicesState): string {
  if (state.saved !== null) return sentences.accountDevicesDetail
  return state.unread ? noticeText[state.unread.kind] : sentences.checking
}

export function accountDevicesFootnote(state: AccountDevicesState): string | undefined {
  return state.failure ? noticeText[state.failure.kind] : undefined
}

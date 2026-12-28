import type { InspectedInvite, WaitingInvite } from "./enterprise-admin"

export type JoinState =
  | { readonly kind: "closed"; readonly next: number }
  | {
      readonly kind: "token"
      readonly next: number
      readonly token: string
      readonly code?: string
    }
  | {
      readonly kind: "inspecting"
      readonly next: number
      readonly token: string
      readonly version: number
    }
  | {
      readonly kind: "review"
      readonly next: number
      readonly token: string
      readonly invite: InspectedInvite
      readonly code?: string
    }
  | {
      readonly kind: "joining"
      readonly next: number
      readonly token: string
      readonly invite: InspectedInvite
      readonly version: number
    }
  | { readonly kind: "unavailable"; readonly next: number }

export type JoinEvent =
  | { readonly kind: "open"; readonly waiting?: WaitingInvite }
  | { readonly kind: "type"; readonly token: string }
  | { readonly kind: "inspect" }
  | {
      readonly kind: "inspected"
      readonly version: number
      readonly invite: InspectedInvite
    }
  | { readonly kind: "join" }
  | { readonly kind: "joined"; readonly version: number }
  | { readonly kind: "failed"; readonly version: number; readonly code: string }
  | { readonly kind: "back" }
  | { readonly kind: "close" }

export const closedJoin: JoinState = { kind: "closed", next: 1 }

const trimmed = (token: string) => token.trim()

export function joinFlow(state: JoinState, event: JoinEvent): JoinState {
  switch (event.kind) {
    case "open":
      if (state.kind !== "closed") return state
      return event.waiting
        ? { kind: "review", next: state.next, ...event.waiting }
        : { kind: "token", next: state.next, token: "" }
    case "type":
      return state.kind === "token"
        ? { kind: "token", next: state.next, token: event.token }
        : state
    case "inspect":
      return state.kind === "token" && trimmed(state.token) !== ""
        ? {
            kind: "inspecting",
            next: state.next + 1,
            token: trimmed(state.token),
            version: state.next,
          }
        : state
    case "inspected":
      return state.kind === "inspecting" && state.version === event.version
        ? { kind: "review", next: state.next, token: state.token, invite: event.invite }
        : state
    case "join":
      return state.kind === "review"
        ? {
            kind: "joining",
            next: state.next + 1,
            token: state.token,
            invite: state.invite,
            version: state.next,
          }
        : state
    case "joined":
      return state.kind === "joining" && state.version === event.version
        ? { kind: "closed", next: state.next }
        : state
    case "failed":
      if (
        (state.kind !== "inspecting" && state.kind !== "joining") ||
        state.version !== event.version
      )
        return state
      if (event.code === "method_not_found")
        return { kind: "unavailable", next: state.next }
      return state.kind === "inspecting"
        ? { kind: "token", next: state.next, token: state.token, code: event.code }
        : {
            kind: "review",
            next: state.next,
            token: state.token,
            invite: state.invite,
            code: event.code,
          }
    case "back":
      return state.kind === "review"
        ? { kind: "token", next: state.next, token: state.token }
        : state
    case "close":
      return { kind: "closed", next: state.next }
  }
}

export const joinVersion = (state: JoinState): number | undefined =>
  state.kind === "inspecting" || state.kind === "joining" ? state.version : undefined

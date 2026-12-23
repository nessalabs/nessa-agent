import {
  noRead,
  shownRead,
  teamReadReducer,
  type Shown,
  type TeamRead,
} from "../../teams/model/team-reads"
import { mayHaveHappened, refusalOf, type CloudRefusal } from "./refusal"

export type HeldChange<C> =
  | { readonly kind: "none" }
  | {
      readonly kind: "sending"
      readonly id: string
      readonly change: C
      readonly again: boolean
    }
  | {
      readonly kind: "unsure"
      readonly id: string
      readonly change: C
      readonly refusal: CloudRefusal
    }
  | { readonly kind: "confirming"; readonly id: string; readonly change: C }
  | {
      readonly kind: "refused"
      readonly id: string
      readonly change: C
      readonly refusal: CloudRefusal
    }

export interface Held<T, C> {
  readonly read: TeamRead<T>
  readonly change: HeldChange<C>
}

export type HeldEvent<T, C> =
  | { readonly type: "ask" }
  | { readonly type: "outdate" }
  | { readonly type: "answer"; readonly seq: number; readonly value: T }
  | { readonly type: "fail"; readonly seq: number; readonly error: unknown }
  | { readonly type: "send"; readonly id: string; readonly change: C }
  | { readonly type: "retry" }
  | { readonly type: "done"; readonly id: string }
  | { readonly type: "refuse"; readonly id: string; readonly refusal: CloudRefusal }
  | { readonly type: "dismiss" }
  | { readonly type: "close" }

export interface HeldView<T, C> {
  readonly read: Shown<T>
  readonly change: HeldChange<C>
  readonly isOutdated: boolean
}

const key = "held"
const none = { kind: "none" } as const

export function nothingHeld<T, C>(): Held<T, C> {
  return { read: { ...noRead<T>(), key }, change: none }
}

export type SettledChange<C> = Extract<
  HeldChange<C>,
  { readonly kind: "none" | "refused" }
>

export function maySend<C>(change: HeldChange<C>): change is SettledChange<C> {
  return change.kind === "none" || change.kind === "refused"
}

function onlyLaterReads<T>(read: TeamRead<T>): TeamRead<T> {
  return { ...read, from: read.asked + 1 }
}

export function heldReducer<T, C>(state: Held<T, C>, event: HeldEvent<T, C>): Held<T, C> {
  const { read, change } = state
  switch (event.type) {
    case "ask":
      return { ...state, read: teamReadReducer(read, { type: "ask", key }) }
    case "outdate":
      return { ...state, read: onlyLaterReads(read) }
    case "answer": {
      const next = teamReadReducer(read, event)
      if (next === read) return state
      return { read: next, change: change.kind === "confirming" ? none : change }
    }
    case "fail": {
      const next = teamReadReducer(read, event)
      if (next === read) return state
      return refusalOf(event.error).kind === "gone"
        ? {
            read: { ...next, value: undefined },
            change: change.kind === "confirming" ? none : change,
          }
        : { ...state, read: next }
    }
    case "send":
      return maySend(change)
        ? {
            ...state,
            change: { kind: "sending", id: event.id, change: event.change, again: false },
          }
        : state
    case "retry":
      return change.kind === "unsure"
        ? {
            ...state,
            change: {
              kind: "sending",
              id: change.id,
              change: change.change,
              again: true,
            },
          }
        : state
    case "done":
      return change.kind === "sending" && change.id === event.id
        ? {
            read: onlyLaterReads(read),
            change: { kind: "confirming", id: change.id, change: change.change },
          }
        : state
    case "refuse":
      if (change.kind !== "sending" || change.id !== event.id) return state
      return {
        read: onlyLaterReads(read),
        change:
          change.again || mayHaveHappened(event.refusal)
            ? {
                kind: "unsure",
                id: change.id,
                change: change.change,
                refusal: event.refusal,
              }
            : {
                kind: "refused",
                id: change.id,
                change: change.change,
                refusal: event.refusal,
              },
      }
    case "dismiss":
      return change.kind === "unsure" || change.kind === "refused"
        ? { read: onlyLaterReads(read), change: none }
        : state
    case "close":
      return {
        read: { ...onlyLaterReads(read), value: undefined, failed: undefined },
        change: none,
      }
  }
}

export function heldView<T, C>(state: Held<T, C>, reread: () => void): HeldView<T, C> {
  const { read, change } = state
  return {
    read: shownRead(read, reread),
    change,
    isOutdated: read.failed !== undefined || read.shown < read.from,
  }
}

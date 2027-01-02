import type { Orientation } from "./turned"

export interface Spot {
  readonly x: number
  readonly y: number
}

export type PhoneButton = "home" | "side" | "delete" | "return"

export type Asked = { readonly id: number } & (
  | { readonly ask: "ready"; readonly isTouchOff: boolean }
  | { readonly ask: "describe" }
  | { readonly ask: "tapElement"; readonly element: string }
  | { readonly ask: "tapSpot"; readonly at: Spot }
  | {
      readonly ask: "drag"
      readonly from: Spot
      readonly to: Spot
      readonly milliseconds: number
    }
  | {
      readonly ask: "touch"
      readonly touch: string
      readonly step: number
      readonly at: Spot
      readonly lifted: boolean
    }
  | { readonly ask: "type"; readonly text: string; readonly byKeys?: boolean }
  | { readonly ask: "press"; readonly button: PhoneButton }
  | { readonly ask: "fold"; readonly degrees: number }
  | { readonly ask: "turn"; readonly to: Orientation }
)

export interface Element {
  readonly element: string
  readonly role: string
  readonly label?: string
  readonly value?: string
  readonly enabled: boolean
  readonly x: number
  readonly y: number
  readonly width: number
  readonly height: number
}

export type Why = "gone" | "touchOff" | "refused" | "notDone" | "perhapsDone"

export const wordsOf = (error: unknown) =>
  error instanceof Error ? error.message : String(error)

export class NotDone extends Error {
  constructor(
    readonly why: Why,
    message: string,
    readonly isBegun = false,
  ) {
    super(message)
  }
}

export const halfDone = (error: unknown) =>
  error instanceof NotDone && error.why === "touchOff"
    ? new NotDone("touchOff", error.message, true)
    : new NotDone("perhapsDone", wordsOf(error))

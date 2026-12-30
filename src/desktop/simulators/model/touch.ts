import type { PhoneInput, Spot } from "./phone-inputs"

export interface Finger {
  readonly x: number
  readonly y: number
}

export interface Box {
  readonly left: number
  readonly top: number
  readonly width: number
  readonly height: number
}

export type Touch = Extract<PhoneInput, { kind: "touch" }>

export const stillTellMs = 1_000
export const whole = 10_000

const part = (length: number, of: number) =>
  Math.round(Math.min(1, Math.max(0, length / of)) * whole)

export const spotIn = ({ left, top, width, height }: Box, finger: Finger): Spot => ({
  x: part(finger.x - left, width),
  y: part(finger.y - top, height),
})

export const spotAt = ({ x, y }: Finger): Spot => ({ x: part(x, 1), y: part(y, 1) })

export const touchDown = (touchId: string, at: Spot): Touch => ({
  kind: "touch",
  touchId,
  step: 0,
  at,
  isLifted: false,
})

export const touchAfter = (touch: Touch, at: Spot, isLifted = false): Touch => ({
  ...touch,
  step: touch.step + 1,
  at,
  isLifted,
})

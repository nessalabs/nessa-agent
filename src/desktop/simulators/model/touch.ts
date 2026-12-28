import type { InputLimits, PhoneInput, Spot } from "./phone-inputs"

export interface Finger {
  readonly x: number
  readonly y: number
  readonly at: number
}

export interface Box {
  readonly left: number
  readonly top: number
  readonly width: number
  readonly height: number
}

export const whole = 10_000
const stillPixels = 6
const heldMs = 450

const part = (length: number, of: number) =>
  Math.round(Math.min(1, Math.max(0, length / of)) * whole)

export const spotIn = ({ left, top, width, height }: Box, finger: Finger): Spot => ({
  x: part(finger.x - left, width),
  y: part(finger.y - top, height),
})

export function inputOfTouch(
  box: Box,
  down: Finger,
  up: Finger,
  { dragMs }: Pick<InputLimits, "dragMs">,
): PhoneInput {
  const milliseconds = Math.min(dragMs, Math.max(1, Math.round(up.at - down.at)))
  const from = spotIn(box, down)
  if (Math.hypot(up.x - down.x, up.y - down.y) >= stillPixels)
    return { kind: "drag", from, to: spotIn(box, up), milliseconds }
  return milliseconds < heldMs
    ? { kind: "tap", at: from }
    : { kind: "drag", from, to: from, milliseconds }
}

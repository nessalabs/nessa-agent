export type OpeningBeat = "waiting" | "glow" | "fill" | "form" | "open"

export const OPENING_BEATS: readonly { beat: OpeningBeat; at: number }[] = Object.freeze([
  Object.freeze({ beat: "glow" as const, at: 0 }),
  Object.freeze({ beat: "fill" as const, at: 1000 }),
  Object.freeze({ beat: "form" as const, at: 2000 }),
  Object.freeze({ beat: "open" as const, at: 2900 }),
])

export function nextBeat(beat: OpeningBeat): OpeningBeat {
  const index = OPENING_BEATS.findIndex((entry) => entry.beat === beat)
  return (OPENING_BEATS[index + 1] ?? OPENING_BEATS[index]).beat
}

export function beatLength(beat: OpeningBeat): number | undefined {
  if (beat === "waiting") return undefined
  const index = OPENING_BEATS.findIndex((entry) => entry.beat === beat)
  const next = OPENING_BEATS[index + 1]
  return next ? next.at - OPENING_BEATS[index].at : undefined
}

export type FieldValue =
  | number
  | {
      to: number
      from?: number
      delay?: number
      duration?: number
      easing?: "out" | "in-out"
    }

export interface SetupField {
  spread: FieldValue
  clear: FieldValue
  x: FieldValue
}

export const FIELD_GROUND = "#121214"
export const FIELD_COLORS = [
  "#6e6e74",
  "#3a3a3f",
  "#9a9aa0",
  "#26262a",
  "#55555b",
] as const

export function setupField(beat: OpeningBeat): SetupField {
  if (beat === "waiting") return { spread: 0, clear: 1, x: 0.5 }
  if (beat === "glow") {
    return {
      spread: { from: 0, to: 0.08, duration: 1000, easing: "out" },
      clear: 1,
      x: 0.5,
    }
  }
  if (beat === "fill") return { spread: { to: 1.25, duration: 1000 }, clear: 1, x: 0.5 }
  if (beat === "form") {
    return {
      spread: { to: 1, duration: 900 },
      clear: { to: 0, delay: 400, duration: 500 },
      x: 0.5,
    }
  }
  return { spread: 1, clear: 0, x: { to: 0.72, duration: 300, easing: "out" } }
}

export function flightTarget(
  tray: { x: number; y: number } | undefined,
  screen: { width: number; height: number },
): { x: number; y: number } {
  if (tray && Number.isFinite(tray.x) && Number.isFinite(tray.y)) return tray
  return { x: Math.max(0, screen.width - 120), y: 12 }
}

export const FLIGHT_MS = 900

export const FLIGHT_LIGHT_PX = 22

export function flightFrames(
  window: { left: number; top: number; width: number; height: number },
  target: { x: number; y: number },
): Keyframe[] {
  if (window.width <= 0 || window.height <= 0) return []
  const sx = FLIGHT_LIGHT_PX / window.width
  const sy = FLIGHT_LIGHT_PX / window.height
  const dx = target.x - (window.left + window.width / 2)
  const dy = target.y - (window.top + window.height / 2)
  const gathered = `scale(${sx}, ${sy})`
  const landed = `translate(${dx}px, ${dy}px) scale(${sx * 0.8}, ${sy * 0.8})`
  return [
    {
      offset: 0,
      transform: "none",
      borderRadius: "22px",
      opacity: 1,
      easing: "cubic-bezier(0.4, 0, 0.2, 1)",
    },
    {
      offset: 0.45,
      transform: gathered,
      borderRadius: "50%",
      opacity: 1,
      easing: "cubic-bezier(0.5, 0, 0.2, 1)",
    },
    { offset: 0.92, transform: landed, borderRadius: "50%", opacity: 1 },
    { offset: 1, transform: landed, borderRadius: "50%", opacity: 0 },
  ]
}

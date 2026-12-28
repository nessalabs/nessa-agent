import type { OpenPlace, WidgetPlace } from "../../model/widget-state"
import type { DisplayMode } from "./messages"

export const offeredModes: readonly DisplayMode[] = ["inline", "fullscreen"]

export function modeOf(place: WidgetPlace): DisplayMode {
  return place === "inline" ? "inline" : "fullscreen"
}

export interface ModeDecision {
  readonly open?: OpenPlace
  readonly answer: DisplayMode
}

export function requestMode(
  place: WidgetPlace,
  mode: DisplayMode,
  declared: readonly DisplayMode[] | undefined,
): ModeDecision {
  const answer = modeOf(place)
  const allowed = offeredModes.includes(mode) && (declared?.includes(mode) ?? true)
  if (place === "inline" && mode === "fullscreen" && allowed)
    return { open: "panel", answer }
  return { answer }
}

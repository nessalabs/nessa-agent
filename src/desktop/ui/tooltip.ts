import type { TooltipSide } from "../model/tooltip-placement"

export interface TooltipAttributes {
  readonly "data-tooltip": string
  readonly "data-tooltip-shortcut"?: string
  readonly "data-tooltip-side"?: TooltipSide
}

export function tooltip(
  text: string,
  { shortcut, side }: { shortcut?: string; side?: TooltipSide } = {},
): TooltipAttributes {
  return {
    "data-tooltip": text,
    ...(shortcut ? { "data-tooltip-shortcut": shortcut } : {}),
    ...(side ? { "data-tooltip-side": side } : {}),
  }
}

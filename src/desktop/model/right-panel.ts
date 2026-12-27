export interface PanelPlace {
  readonly open: boolean
  readonly width: number
}

export const PANEL_MIN_WIDTH = 260
export const PANEL_MAX_WIDTH = 560
export const PANEL_DEFAULT_WIDTH = 360
export const PANEL_WINDOW_SHARE = 0.34

export const closedPanel: PanelPlace = { open: false, width: PANEL_DEFAULT_WIDTH }

export function clampPanel(width: number): number {
  return Math.round(Math.min(Math.max(width, PANEL_MIN_WIDTH), PANEL_MAX_WIDTH))
}

export function panelWidth(asked: number, windowWidth: number): number {
  return Math.min(
    clampPanel(asked),
    Math.max(PANEL_MIN_WIDTH, Math.floor(windowWidth * PANEL_WINDOW_SHARE)),
  )
}

export function parsePanel(stored: unknown): PanelPlace {
  if (typeof stored !== "string") return closedPanel
  try {
    const value = JSON.parse(stored) as Partial<PanelPlace> | null
    const width =
      typeof value?.width === "number" && Number.isFinite(value.width)
        ? clampPanel(value.width)
        : PANEL_DEFAULT_WIDTH
    return { open: value?.open === true, width }
  } catch {
    return closedPanel
  }
}

export const serializePanel = (place: PanelPlace) => JSON.stringify(place)

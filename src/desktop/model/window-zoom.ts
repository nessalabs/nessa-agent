import zoom from "../../host/window-zoom.json"

export type WindowZoom = number

export const zoomSteps: readonly WindowZoom[] = zoom.steps

export const DEFAULT_ZOOM: WindowZoom = zoom.default

export function parseZoom(value: unknown): WindowZoom {
  const factor = typeof value === "string" && value.trim() !== "" ? Number(value) : value
  return zoomSteps.find((step) => step === factor) ?? DEFAULT_ZOOM
}

const at = (zoom: WindowZoom) =>
  zoomSteps.indexOf(zoomSteps.includes(zoom) ? zoom : DEFAULT_ZOOM)

export function zoomedIn(zoom: WindowZoom): WindowZoom {
  return zoomSteps[Math.min(at(zoom) + 1, zoomSteps.length - 1)]
}

export function zoomedOut(zoom: WindowZoom): WindowZoom {
  return zoomSteps[Math.max(at(zoom) - 1, 0)]
}

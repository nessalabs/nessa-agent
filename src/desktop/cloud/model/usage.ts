export interface Meter {
  readonly used: number
  readonly most: number | null
}

export interface CloudUsage {
  readonly tier: "free" | "pro" | "max" | "custom"
  readonly publishing: "on" | "paused"
  readonly publishedPages: Meter
  readonly liveSeconds: Meter
  readonly storedBytes: Meter
  readonly readAt: number
}

export function meterFull(meter: Meter): boolean {
  return meter.most !== null && meter.used >= meter.most
}

export function aHigherPlanHelps(tier: CloudUsage["tier"]): boolean {
  return tier === "free" || tier === "pro"
}

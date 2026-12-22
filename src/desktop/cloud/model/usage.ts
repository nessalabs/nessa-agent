export interface Meter {
  readonly used: number
  readonly most: number | null
}

export interface CloudUsage {
  readonly tier: "free" | "pro" | "max" | "custom"
  readonly publishing: "on" | "paused"
  readonly publishedPages: Meter
  readonly liveSeconds: Meter
  readonly copiedBytes: Meter
  readonly readAt: number
}

export function meterShare(meter: Meter): number | null {
  if (meter.most === null) return null
  if (meter.most <= 0) return 1
  return Math.min(1, Math.max(0, meter.used / meter.most))
}

export function meterFull(meter: Meter): boolean {
  return meter.most !== null && meter.used >= meter.most
}

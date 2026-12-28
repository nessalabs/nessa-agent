import { meterFull, type CloudUsage, type Meter } from "../../cloud/model/usage"

export type UsageFigureId = "published" | "live" | "stored"

export interface UsageFigure {
  readonly id: UsageFigureId
  readonly label: string
  readonly used: number
  readonly limit: number | null
  readonly usedText: string
  readonly limitText: string | null
  readonly unit?: string
  readonly full: boolean
}

const hour = 3600
const mebibyte = 1024 ** 2
const gibibyte = 1024 ** 3

export const usageLabels: Readonly<Record<UsageFigureId, string>> = {
  published: "Published",
  live: "Live time",
  stored: "Storage",
}

export function planText(usage: CloudUsage, tierName: string): string {
  return usage.publishing === "paused" ? "Publishing is paused" : `${tierName} plan`
}

export function usageFigures(usage: CloudUsage): readonly UsageFigure[] {
  const { storedBytes, liveSeconds, publishedPages } = usage
  const gigabytes = (storedBytes.most ?? storedBytes.used) >= gibibyte
  return [
    figure("published", publishedPages, 1),
    figure("live", liveSeconds, hour, "hours", "hour"),
    figure(
      "stored",
      storedBytes,
      gigabytes ? gibibyte : mebibyte,
      gigabytes ? "GB" : "MB",
    ),
  ]
}

function figure(
  id: UsageFigureId,
  meter: Meter,
  size: number,
  unit?: string,
  unitForOne = unit,
): UsageFigure {
  const full = meterFull(meter)
  const limitText = meter.most === null ? null : figureLimitText(meter.most / size)
  const usedText = figureText(meter.used / size, full ? null : limitText)
  const shownUnit = (limitText ?? usedText) === "1" ? unitForOne : unit
  return {
    id,
    label: usageLabels[id],
    used: meter.used / size,
    limit: meter.most === null ? null : meter.most / size,
    usedText,
    limitText,
    ...(shownUnit === undefined ? {} : { unit: shownUnit }),
    full,
  }
}

function figureText(value: number, notYet: string | null): string {
  if (value > 0 && value < 0.1) return "<0.1"
  const tenths = Math.floor(value * 10)
  const text = tenthsText(tenths)
  if (text !== notYet) return text
  return tenths > 1 ? tenthsText(tenths - 1) : "<0.1"
}

function figureLimitText(value: number): string {
  return tenthsText(value > 0 ? Math.max(1, Math.floor(value * 10)) : 0)
}

const written = new Intl.NumberFormat("en-US", { maximumFractionDigits: 1 })

function tenthsText(tenths: number): string {
  return written.format(tenths / 10)
}

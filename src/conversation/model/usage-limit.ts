export type UsageLimitNotice = {
  readonly provider: string
  readonly recovery: "timed_reset" | "user_action" | "unknown"
  readonly resetsAtMs?: number
  readonly resetsAtClientMs?: number
  readonly autoResuming?: boolean
  readonly planName?: string
  readonly upgradeUrl?: string
}

export const USAGE_LIMIT_TITLE = "Usage limit reached"

export const USAGE_LIMIT_UPGRADE = "Upgrade"

export function usageLimitUpgradeUrl(limit: UsageLimitNotice): string | undefined {
  return limit.planName === undefined ? undefined : limit.upgradeUrl
}

export const USAGE_LIMIT_TOGGLE = "Auto-continue this project's threads when limits reset"

const monthDay = new Intl.DateTimeFormat("en-US", {
  month: "short",
  day: "numeric",
})
const clock = new Intl.DateTimeFormat("en-US", {
  hour: "numeric",
  minute: "2-digit",
})

export function formatUsageLimitReset(resetsAtMs: number): string {
  return `${monthDay.format(resetsAtMs)} at ${clock.format(resetsAtMs)}`
}

export function usageLimitOnClientClock(
  limit: UsageLimitNotice,
  serverNowMs: number,
  receivedAtMs: number,
): UsageLimitNotice {
  if (limit.resetsAtMs === undefined) return limit
  return {
    ...limit,
    resetsAtClientMs: receivedAtMs + (limit.resetsAtMs - serverNowMs),
  }
}

export function usageLimitDetail(
  limit: UsageLimitNotice,
  preferenceOn: boolean,
  nowMs: number,
): string {
  if (limit.recovery === "user_action")
    return "An account change is required before this thread can continue."
  if (limit.recovery !== "timed_reset" || limit.resetsAtMs === undefined)
    return "Reset time unknown"
  const when = formatUsageLimitReset(limit.resetsAtMs)
  if (limit.autoResuming === true) return `Auto-resuming ${when}`
  const due = limit.resetsAtClientMs ?? limit.resetsAtMs
  if (preferenceOn && due > nowMs) return "Scheduling failed."
  return `Resets ${when}`
}

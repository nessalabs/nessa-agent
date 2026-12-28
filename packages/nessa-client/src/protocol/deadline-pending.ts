export function clientDueAtMs(
  dueAtMs: number,
  serverNowMs: number,
  receivedAtMs: number,
): number {
  return receivedAtMs + (dueAtMs - serverNowMs)
}

export function deadlinePendingLine(
  deadline: {
    readonly dueAtMs: number
    readonly effect: "allow" | "deny"
    readonly stopsTurn: boolean
  },
  nowMs: number,
): string {
  const outcome =
    deadline.effect === "allow" ? "allowed automatically" : "denied automatically"
  const stop = deadline.stopsTurn ? " and the agent stops" : ""
  const remainingMs = deadline.dueAtMs - nowMs
  if (!Number.isFinite(remainingMs) || remainingMs <= 0)
    return `If nobody answers, this is ${outcome}${stop}.`
  const seconds = Math.ceil(remainingMs / 1000)
  return `If nobody answers within ${within(seconds)}, this is ${outcome}${stop}.`
}

const counted = (count: number, unit: string) =>
  `${count} ${unit}${count === 1 ? "" : "s"}`

function within(seconds: number): string {
  if (seconds >= 3600) {
    const minutes = Math.floor((seconds % 3600) / 60)
    const hours = counted(Math.floor(seconds / 3600), "hour")
    return minutes === 0 ? hours : `${hours} ${counted(minutes, "minute")}`
  }
  return seconds > 60
    ? counted(Math.ceil(seconds / 60), "minute")
    : counted(seconds, "second")
}

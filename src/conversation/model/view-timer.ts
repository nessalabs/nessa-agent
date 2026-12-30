import { clientDueAtMs } from "@nessa/client/internal"

export type TimerControl =
  "pause" | "resume" | "cancel" | "undo" | "more" | "done" | "restart"

export type TimerFacts = { label: string; seconds: number }

export type ViewClock = {
  state: "running" | "paused" | "cancelled" | "finished"
  revision: number
  lengthMs: number
  endsAtMs?: number
  leftMs?: number
  openUntilMs?: number
}

export type TimerPress = {
  viewId: string
  ifRevision: number
  control: TimerControl
}

export function clockOnClient(
  clock: ViewClock,
  serverNowMs: number,
  receivedAtMs: number,
): ViewClock {
  const here = (at: number) => clientDueAtMs(at, serverNowMs, receivedAtMs)
  return {
    ...clock,
    ...(clock.endsAtMs === undefined ? {} : { endsAtMs: here(clock.endsAtMs) }),
    ...(clock.openUntilMs === undefined ? {} : { openUntilMs: here(clock.openUntilMs) }),
  }
}

export function leftOf(clock: ViewClock, nowMs: number): number {
  return clock.state === "running"
    ? Math.max(0, (clock.endsAtMs ?? 0) - nowMs)
    : (clock.leftMs ?? 0)
}

export const isOpen = (clock: ViewClock, nowMs: number): boolean =>
  clock.openUntilMs !== undefined && nowMs <= clock.openUntilMs

const two = (value: number) => String(value).padStart(2, "0")

export function timeLeftText(leftMs: number): string {
  const seconds = Math.ceil(leftMs / 1000)
  const hours = Math.floor(seconds / 3600)
  const minutes = Math.floor((seconds % 3600) / 60)
  return hours > 0
    ? `${hours}:${two(minutes)}:${two(seconds % 60)}`
    : `${minutes}:${two(seconds % 60)}`
}

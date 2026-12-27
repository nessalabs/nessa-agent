import type { Activity, Message } from "./transcript"
import { shownActivity } from "./transcript"

export const transcriptViews = [
  { id: "detailed", label: "Detailed" },
  { id: "compact", label: "Compact" },
] as const

export type TranscriptView = (typeof transcriptViews)[number]["id"]

export const defaultTranscriptView: TranscriptView = "detailed"

export function parseTranscriptView(value: unknown): TranscriptView {
  return transcriptViews.find((view) => view.id === value)?.id ?? defaultTranscriptView
}

export const compactActivityLabel = "Working"

export function liveActivity(
  view: TranscriptView,
  messages: readonly Message[],
  activity: Activity | null,
): Activity | null {
  if (!activity) return null
  if (activity.setup) return activity
  if (view === "compact") return { label: compactActivityLabel, since: activity.since }
  return shownActivity(messages, activity)
}

import type { ViewClock } from "../../conversation"
import { ChatPreview } from "./chat-preview"

const minute = 60_000

const clocks: Record<string, Omit<ViewClock, "revision" | "lengthMs">> = {
  running: { state: "running", endsAtMs: 19 * minute + 42_000 },
  hours: { state: "running", endsAtMs: 82 * minute + 5_000 },
  day: { state: "running", endsAtMs: 682 * minute + 5_000 },
  paused: { state: "paused", leftMs: 12 * minute + 4_000 },
  rang: { state: "finished", endsAtMs: 0, openUntilMs: 60 * minute },
  over: { state: "finished", endsAtMs: 0 },
  cancelled: {
    state: "cancelled",
    leftMs: 12 * minute + 4_000,
    openUntilMs: 10 * minute,
  },
}

const LONG = "-long"

export function TimerPreview({ name }: { name: string }) {
  const state = name.replace(LONG, "")
  const clock = (Object.hasOwn(clocks, state) && clocks[state]) || clocks["running"]
  const label = name.endsWith(LONG)
    ? "Take the sourdough out of the oven and turn it"
    : "20 minute timer"
  return (
    <ChatPreview
      asked="set a timer for 20 mins"
      answered="It’s running."
      running={false}
      shows={{
        views: [
          {
            viewId: "0123456789abcdef0123456789abcdef",
            version: "1.0",
            state: "open",
            kind: "timer",
            timer: { label, seconds: 1200 },
            clock: {
              ...clock,
              revision: 1,
              lengthMs: state === "day" ? 720 * minute : 20 * minute,
            },
            fallback: "A 20 minute timer is running.",
          },
        ],
      }}
    />
  )
}

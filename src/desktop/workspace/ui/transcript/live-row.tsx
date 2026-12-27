import { useNow } from "../../../../clock"
import { type Activity, type Message } from "../../model/transcript"
import { liveActivity, type TranscriptView } from "../../model/transcript-view"
import { elapsed } from "../../model/time-labels"
import { WorkingWords } from "../chrome/working-words"
import { useSettledWorking } from "../chrome/use-settled-working"

export function LiveRow({
  activity: reported,
  after,
  view = "detailed",
  waitsFor,
}: {
  activity: Activity | null
  after: readonly Message[]
  view?: TranscriptView
  waitsFor?: "answer" | "approval"
}) {
  const settled = useSettledWorking(reported !== null, reported?.since)
  if (!reported) return null
  const shown = liveActivity(view, after, reported)
  const drawn = shown !== null && settled
  const activity = shown ?? reported
  if (waitsFor)
    return (
      <div className="workspace-live" role="status">
        Waiting for your {waitsFor}
      </div>
    )
  return (
    <div className={drawn ? "workspace-live" : "workspace-live-spoken"} role="status">
      <WorkingWords working={drawn} settled>
        {activity.label}
      </WorkingWords>
      {drawn ? <LiveTime since={activity.since} /> : null}
    </div>
  )
}

function LiveTime({ since }: { since: number }) {
  const now = useNow(1000)
  return <span className="workspace-live-time">{elapsed(since, now)}</span>
}

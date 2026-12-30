import { useEffect, useLayoutEffect, useRef, useState } from "react"
import { AlarmClock, Bell, Check, Pause, Play, X } from "lucide-react"
import {
  MiniView,
  MiniViewAction,
  MiniViewNote,
  MiniViewTile,
} from "@nessa-ui/react/mini-view"
import { Stat } from "@nessa-ui/react/stat"
import { useNow } from "../../clock"
import type { AgentView } from "../model/agent-view"
import {
  isOpen,
  leftOf,
  timeLeftText,
  type TimerControl,
  type TimerFacts,
  type TimerPress,
  type ViewClock,
} from "../model/view-timer"
import "./timer-card.css"

const TEN_HOURS_MS = 36_000_000
const FAILED = "That didn’t reach Nessa. Try again."

const hourMinute = new Intl.DateTimeFormat(undefined, {
  hour: "numeric",
  minute: "2-digit",
})

type Controls = {
  busy: boolean
  restarting: boolean
  press: (control: TimerControl) => void
}

function TimeLeft({ clock }: { clock: ViewClock }) {
  return <span role="timer">{timeLeftText(leftOf(clock, useNow(250)))}</span>
}

function GoingTimer({
  clock,
  facts,
  busy,
  press,
}: { clock: ViewClock; facts: TimerFacts } & Omit<Controls, "restarting">) {
  const paused = clock.state === "paused"
  return (
    <MiniView shape="bar" tone="orange" label={`Timer, ${facts.label}`}>
      <span className="timer-card-controls" data-paired-actions="">
        <MiniViewAction
          key="toggle"
          size="round"
          tone="orange"
          label={paused ? "Resume" : "Pause"}
          disabled={busy}
          onClick={() => press(paused ? "resume" : "pause")}
        >
          {paused ? <Play fill="currentColor" /> : <Pause fill="currentColor" />}
        </MiniViewAction>
        <MiniViewAction
          size="round"
          label="Cancel the timer"
          disabled={busy}
          onClick={() => press("cancel")}
        >
          <X />
        </MiniViewAction>
      </span>
      <Stat
        size="lg"
        className={
          clock.lengthMs < TEN_HOURS_MS
            ? "timer-card-left"
            : "timer-card-left timer-card-long"
        }
        caption={facts.label}
        value={<TimeLeft clock={clock} />}
      />
    </MiniView>
  )
}

function RungTimer({
  facts,
  busy,
  press,
}: { facts: TimerFacts } & Omit<Controls, "restarting">) {
  return (
    <MiniView shape="bar" label={`Time’s up, ${facts.label}`} className="timer-card-rung">
      <MiniViewTile tone="orange" className="timer-card-bell">
        <Bell />
      </MiniViewTile>
      <span className="timer-card-words">
        <strong className="nessa-text-6">Time’s up</strong>
        <span className="nessa-text-4">{facts.label}</span>
      </span>
      <MiniViewAction
        aria-label="5 more minutes"
        disabled={busy}
        onClick={() => press("more")}
      >
        +5 min
      </MiniViewAction>
      <MiniViewAction
        size="round"
        emphasis="main"
        label="Done"
        disabled={busy}
        onClick={() => press("done")}
      >
        <Check />
      </MiniViewAction>
    </MiniView>
  )
}

function StoppedTimer({
  clock,
  facts,
  busy,
  restarting,
  press,
}: { clock: ViewClock; facts: TimerFacts } & Controls) {
  const open = isOpen(clock, useNow(1_000))
  if (clock.state === "finished") {
    if (open) return <RungTimer {...{ facts, busy, press }} />
    return (
      <MiniViewNote
        leading={
          <MiniViewTile tone="orange">
            <AlarmClock />
          </MiniViewTile>
        }
        title={facts.label}
        detail={`Ended at ${hourMinute.format(clock.endsAtMs)}`}
        action={
          <MiniViewAction
            size="small"
            disabled={restarting}
            onClick={() => press("restart")}
          >
            Restart
          </MiniViewAction>
        }
      />
    )
  }
  return (
    <MiniViewNote
      leading={
        <MiniViewTile>
          <AlarmClock />
        </MiniViewTile>
      }
      title="Timer cancelled"
      detail={`${timeLeftText(clock.leftMs ?? 0)} left, ${facts.label}`}
      action={
        open ? (
          <MiniViewAction size="small" disabled={busy} onClick={() => press("undo")}>
            Undo
          </MiniViewAction>
        ) : undefined
      }
    />
  )
}

const saidOf = (clock: ViewClock, facts: TimerFacts): string => {
  if (clock.state === "cancelled") return "Timer cancelled"
  if (clock.state === "paused") return "Timer paused"
  return clock.state === "finished" && clock.openUntilMs !== undefined
    ? `Time’s up, ${facts.label}`
    : ""
}

export function TimerCard({
  view,
  facts,
  disabled,
  onTimer,
}: {
  view: AgentView
  facts: TimerFacts
  disabled: boolean
  onTimer: (press: TimerPress) => Promise<void>
}) {
  const { clock, viewId } = view
  const place = useRef<HTMLDivElement>(null)
  const pressedHere = useRef(false)
  const [pressed, setPressed] = useState<Omit<TimerPress, "viewId">>()
  const [failed, setFailed] = useState<number>()
  const [said, setSaid] = useState("")
  const revision = clock?.revision
  const seen = useRef(revision)

  useEffect(() => {
    if (!clock || seen.current === clock.revision) return
    seen.current = clock.revision
    setSaid(saidOf(clock, facts))
  }, [clock, facts])

  useLayoutEffect(() => {
    if (!pressedHere.current) return
    pressedHere.current = false
    const { activeElement, body } = document
    if (activeElement === body) place.current?.querySelector("button")?.focus()
  }, [revision])

  if (!clock || revision === undefined)
    return (
      <MiniViewNote
        className="timer-card"
        data-view={viewId}
        leading={
          <MiniViewTile>
            <AlarmClock />
          </MiniViewTile>
        }
        title={facts.label}
        detail="This timer can’t be shown right now"
      />
    )

  const waits = pressed?.ifRevision === revision
  const busy = disabled || waits
  const restarting = disabled || (waits && pressed.control === "restart")
  const press = (control: TimerControl) => {
    pressedHere.current = true
    setPressed({ ifRevision: revision, control })
    setFailed(undefined)
    onTimer({ viewId, ifRevision: revision, control }).catch((error: unknown) => {
      console.warn("A timer was not changed", error)
      setPressed(undefined)
      setFailed(revision)
    })
  }
  const shown = { clock, facts, busy, press }
  return (
    <div ref={place} className="timer-card" data-view={viewId} data-timer={clock.state}>
      {clock.state === "running" || clock.state === "paused" ? (
        <GoingTimer {...shown} />
      ) : (
        <StoppedTimer {...shown} restarting={restarting} />
      )}
      {failed === revision ? (
        <p role="alert" className="timer-card-failed nessa-text-3">
          {FAILED}
        </p>
      ) : null}
      <p role="status" className="sr-only">
        {said}
      </p>
    </div>
  )
}

import { useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog, DialogClose } from "@nessa-ui/react/dialog"
import { useClock, useNow } from "../../../clock"
import { ChoiceMenu } from "../../ui/choice-menu"
import { useReminderPresets } from "../adapters/reminder-presets"
import {
  choiceDay,
  daysAway,
  defaultPresets,
  hasTime,
  minutesLabel,
  morningIn,
  presetTime,
  timeOfDay,
  whenLabel,
  whenOptions,
} from "../model/times"
import { halfHours, MonthCalendar, sameDay, startOf, TimeColumn } from "./day-and-time"
import "./reminders.css"

export function PickTime({
  until,
  onSet,
  onClose,
}: {
  until: number | null
  onSet: (at: number) => void
  onClose: () => void
}) {
  const clock = useClock()
  const now = useNow(1_000)
  const [start] = useState(() => {
    return new Date(until && until > now ? until : morningIn(1, now))
  })
  const [day, setDay] = useState(() => startOf(start))
  const [minutes, setMinutes] = useState<number | null>(
    start.getHours() * 60 + start.getMinutes(),
  )
  const today = new Date(now)
  const at =
    minutes === null
      ? null
      : new Date(day.getFullYear(), day.getMonth(), day.getDate(), 0, minutes).getTime()
  const isAhead = at !== null && at > now
  const away = at === null ? 0 : daysAway(at, now)
  const save = () => {
    if (at === null || at <= clock()) return
    onClose()
    onSet(at)
  }
  return (
    <Dialog
      open
      onOpenChange={(next) => {
        if (!next) onClose()
      }}
      size="sm"
      className="remind-dialog"
      title="Remind me"
      footer={
        <>
          <p className="remind-says" role="status">
            {at === null
              ? "Type a time such as 9:30 am"
              : !isAhead
                ? "That time has passed"
                : away < 2
                  ? whenLabel(at, now)
                  : `${whenLabel(at, now)}, in ${away} days`}
          </p>
          <DialogClose asChild>
            <Button variant="tinted">Cancel</Button>
          </DialogClose>
          <Button variant="inverse" disabled={!isAhead} onClick={save}>
            Set reminder
          </Button>
        </>
      }
    >
      <div className="remind-pick">
        <MonthCalendar value={day} today={today} onChange={setDay} />
        <TimeColumn
          key={String(sameDay(day, today))}
          value={minutes}
          first={sameDay(day, today) ? today.getHours() * 60 + today.getMinutes() : -1}
          onChange={setMinutes}
          onEnter={save}
        />
      </div>
    </Dialog>
  )
}

const timeOptions = halfHours.map((minutes) => ({
  id: String(minutes),
  label: minutesLabel(minutes),
}))

export function EditPresets({ onClose }: { onClose: () => void }) {
  const now = useClock()()
  const [kept, keep] = useReminderPresets()
  const [presets, setPresets] = useState(kept)
  const set = (at: number, next: Partial<(typeof presets)[number]>) =>
    setPresets(presets.map((each, index) => (index === at ? { ...each, ...next } : each)))
  return (
    <Dialog
      open
      onOpenChange={(next) => {
        if (!next) onClose()
      }}
      size="sm"
      className="remind-dialog"
      title="Reminder presets"
      description="The four choices in every chat’s Remind me menu."
      footer={
        <>
          <Button
            variant="plain"
            className="remind-defaults"
            onClick={() => setPresets(defaultPresets)}
          >
            Use defaults
          </Button>
          <DialogClose asChild>
            <Button variant="tinted">Cancel</Button>
          </DialogClose>
          <Button
            variant="inverse"
            onClick={() => {
              keep(presets)
              onClose()
            }}
          >
            Save
          </Button>
        </>
      }
    >
      <ul className="remind-presets">
        {presets.map((each, at) => (
          <li key={at}>
            <ChoiceMenu
              label={`Preset ${at + 1}`}
              value={each.when}
              options={whenOptions}
              align="start"
              className="remind-menu"
              onChange={(when) => set(at, { when })}
            />
            {hasTime(each) ? (
              <ChoiceMenu
                label={`Time of preset ${at + 1}`}
                value={String(each.at)}
                options={timeOptions}
                align="start"
                className="remind-menu"
                onChange={(next) => set(at, { at: Number(next) })}
              />
            ) : (
              <span />
            )}
            <span className="remind-example">
              <span>{choiceDay(presetTime(each, now), now)}</span>
              <span>{timeOfDay(presetTime(each, now))}</span>
            </span>
          </li>
        ))}
      </ul>
    </Dialog>
  )
}

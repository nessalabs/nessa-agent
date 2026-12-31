import { useEffect, useRef, useState, type KeyboardEvent } from "react"
import { Input } from "@nessa-ui/react/input"
import { IconButton } from "../../ui/icon-button"
import { minutesLabel, monthDays, readTime } from "../model/times"

const monthName = new Intl.DateTimeFormat("en-US", { month: "long", year: "numeric" })
const fullDay = new Intl.DateTimeFormat("en-US", {
  weekday: "long",
  month: "long",
  day: "numeric",
})
const dayLetters = ["S", "M", "T", "W", "T", "F", "S"]
export const halfHours = Array.from({ length: 48 }, (_, at) => at * 30)

export const startOf = (date: Date) =>
  new Date(date.getFullYear(), date.getMonth(), date.getDate())
export const sameDay = (a: Date, b: Date) => startOf(a).getTime() === startOf(b).getTime()

const steps: Readonly<Record<string, number>> = {
  ArrowLeft: -1,
  ArrowRight: 1,
  ArrowUp: -7,
  ArrowDown: 7,
}

export function MonthCalendar({
  value,
  today,
  onChange,
}: {
  value: Date
  today: Date
  onChange: (day: Date) => void
}) {
  const [shown, setShown] = useState({
    year: value.getFullYear(),
    month: value.getMonth(),
  })
  const grid = useRef<HTMLDivElement>(null)
  const follow = useRef(false)
  const move = (by: number) => {
    const next = new Date(shown.year, shown.month + by, 1)
    setShown({ year: next.getFullYear(), month: next.getMonth() })
  }
  const pick = (day: Date) => {
    onChange(day)
    setShown({ year: day.getFullYear(), month: day.getMonth() })
  }
  useEffect(() => {
    if (!follow.current) return
    follow.current = false
    grid.current?.querySelector<HTMLElement>('[aria-pressed="true"]')?.focus()
  }, [value])
  const onKeyDown = (event: KeyboardEvent) => {
    const step = Object.hasOwn(steps, event.key) ? steps[event.key] : undefined
    const paged = event.key === "PageUp" ? -1 : event.key === "PageDown" ? 1 : 0
    if (step === undefined && paged === 0) return
    event.preventDefault()
    const length = new Date(
      value.getFullYear(),
      value.getMonth() + paged + 1,
      0,
    ).getDate()
    const to =
      step === undefined
        ? new Date(
            value.getFullYear(),
            value.getMonth() + paged,
            Math.min(value.getDate(), length),
          )
        : new Date(value.getFullYear(), value.getMonth(), value.getDate() + step)
    follow.current = true
    pick(to < startOf(today) ? startOf(today) : to)
  }
  const isFirst = shown.year === today.getFullYear() && shown.month === today.getMonth()
  const days = monthDays(shown.year, shown.month)
  const focusable =
    days.find(({ date, isInMonth }) => isInMonth && sameDay(date, value)) ??
    days.find(({ date, isInMonth }) => isInMonth && date >= startOf(today))
  return (
    <div className="remind-calendar">
      <div className="remind-calendar-head">
        <span aria-live="polite">
          {monthName.format(new Date(shown.year, shown.month, 1))}
        </span>
        <IconButton
          icon="chevronLeft"
          label="Previous month"
          size="sm"
          disabled={isFirst}
          onClick={() => move(-1)}
        />
        <IconButton
          icon="chevronRight"
          label="Next month"
          size="sm"
          onClick={() => move(1)}
        />
      </div>
      <div className="remind-days" aria-hidden="true">
        {dayLetters.map((letter, at) => (
          <span key={at}>{letter}</span>
        ))}
      </div>
      <div
        ref={grid}
        className="remind-days"
        role="group"
        aria-label="Day"
        onKeyDown={onKeyDown}
      >
        {days.map(({ date, isInMonth }) => (
          <button
            key={date.getTime()}
            type="button"
            className="remind-day"
            tabIndex={date === focusable?.date ? 0 : -1}
            aria-label={fullDay.format(date)}
            aria-pressed={sameDay(date, value)}
            aria-current={sameDay(date, today) ? "date" : undefined}
            data-outside={isInMonth ? undefined : ""}
            disabled={date < startOf(today)}
            onClick={() => pick(date)}
          >
            {date.getDate()}
          </button>
        ))}
      </div>
    </div>
  )
}

export function TimeColumn({
  value,
  first,
  onChange,
  onEnter,
}: {
  value: number | null
  first: number
  onChange: (minutes: number | null) => void
  onEnter: () => void
}) {
  const [text, setText] = useState(value === null ? "" : minutesLabel(value))
  const list = useRef<HTMLDivElement>(null)
  const isTyped = useRef(true)
  useEffect(() => {
    if (!isTyped.current || value === null) return
    const box = list.current
    const near = Math.floor(value / 30) * 30
    const row = box?.querySelector<HTMLElement>(`[data-minutes="${near}"]`)
    if (box && row) box.scrollTop = row.offsetTop - box.clientHeight / 2 + 16
  }, [value])
  return (
    <div className="remind-time">
      <Input
        aria-label="Time"
        value={text}
        placeholder="9:30 am"
        aria-invalid={value === null}
        onChange={(event) => {
          isTyped.current = true
          setText(event.target.value)
          onChange(readTime(event.target.value))
        }}
        onKeyDown={(event) => {
          if (event.key === "Enter") onEnter()
        }}
        onBlur={() => {
          if (value !== null) setText(minutesLabel(value))
        }}
      />
      <div ref={list} className="remind-times" role="group" aria-label="Times">
        {halfHours
          .filter((minutes) => minutes > first)
          .map((minutes) => (
            <button
              key={minutes}
              type="button"
              data-minutes={minutes}
              aria-pressed={minutes === value}
              onClick={() => {
                isTyped.current = false
                setText(minutesLabel(minutes))
                onChange(minutes)
              }}
            >
              {minutesLabel(minutes)}
            </button>
          ))}
      </div>
    </div>
  )
}

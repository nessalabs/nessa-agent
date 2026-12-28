import type { WorkflowStarts } from "@nessa/client"

import { aheadOf, type Desk } from "../desk"
import { withStarts } from "../model/form"
import {
  aheadWords,
  dayName,
  elsewhere,
  nth,
  sameStarts,
  startsOf,
  steady,
  timeText,
  whenOf,
  whenPicked,
  zoneFor,
  type Often,
  type When,
} from "../model/when"
import { button, make } from "./make"

export const here = () => Intl.DateTimeFormat().resolvedOptions().timeZone

const choices: readonly (readonly [Often | "press", string])[] = [
  ["press", "When I press Run"],
  ["once", "Once"],
  ["minutes", "Every few minutes"],
  ["day", "Every day"],
  ["weekdays", "Weekdays"],
  ["days", "Certain days"],
  ["month", "Every month"],
]

const mostDays = 28

function select<Value extends string>(
  label: string,
  of: readonly (readonly [Value, string])[],
  value: Value,
  picked: (value: Value) => void,
): HTMLSelectElement {
  const made = make(
    "select",
    { label },
    ...of.map(([value, text]) => make("option", { value }, text)),
  )
  made.value = value
  made.addEventListener("change", () => {
    const found = of.find(([value]) => value === made.value)
    if (found) picked(found[0])
  })
  return made
}

export function stays(element: HTMLElement, desk: Desk, show: () => void): HTMLElement {
  const leave = desk.hear(() => (element.isConnected ? show() : leave()))
  show()
  return element
}

export function aheadPart(desk: Desk): HTMLElement {
  const words = make("p", {})
  const again = button(
    "Turn it on again",
    () => {
      desk.turnOn()
      const card = part.closest(".card")
      card?.querySelector<HTMLElement>("select, textarea")?.focus({ preventScroll: true })
    },
    "btn go",
  )
  const part: HTMLElement = make("div", { className: "ahead" }, words, again)
  part.setAttribute("aria-live", "polite")
  return stays(part, desk, () => {
    const ahead = aheadOf(desk.state())
    part.hidden = desk.state().opened?.form.starts === undefined
    words.textContent = ahead ? aheadWords(ahead) : ""
    words.classList.toggle("bad", ahead?.off !== undefined)
    again.hidden = ahead?.off === undefined
  })
}

export function startsPart(desk: Desk): HTMLElement {
  const part = make("div", { className: "when" })
  let shown: WorkflowStarts | undefined
  let when: When | undefined

  const put = (now: When | undefined) => {
    const { opened } = desk.state()
    if (!opened || now?.often === "own") return
    when = now
    shown = now && startsOf(now, zoneFor(opened.form.starts, here()))
    empty.hidden = now === undefined || shown !== undefined
    if (!sameStarts(opened.form.starts, shown))
      desk.edit(withStarts(opened.form, shown), "starts")
  }

  const empty = make("p", { hidden: true }, "Pick a day, and it starts by itself then.")

  const time = (at: Parameters<typeof timeText>[0]) => {
    const made = make("input", { type: "time", label: "Time", value: timeText(at) })
    made.addEventListener("input", () => {
      const [hour, minute] = made.value.split(":").map(Number)
      if (!when || !("hour" in when) || hour === undefined || minute === undefined) return
      put({ ...when, hour, minute })
    })
    return made
  }

  const date = (at: string | undefined) => {
    const made = make("input", { type: "date", label: "Day", value: at ?? "" })
    made.addEventListener("input", () => {
      if (when?.often === "once" && made.value) put({ ...when, date: made.value })
    })
    return made
  }

  const dayButton = (day: number) => {
    const made = button(
      dayName(day).slice(0, 1),
      () => {
        if (when?.often !== "days") return
        const isOn = when.days.includes(day)
        if (isOn && when.days.length === 1) return
        const others = when.days.filter((each) => each !== day)
        const days = isOn ? others : [...others, day].sort((a, b) => a - b)
        put({ ...when, days })
        made.setAttribute("aria-pressed", String(!isOn))
      },
      "",
    )
    made.setAttribute("aria-label", dayName(day))
    made.setAttribute(
      "aria-pressed",
      String(when?.often === "days" && when.days.includes(day)),
    )
    return made
  }

  const parts = (at: When | undefined): readonly HTMLElement[] => {
    switch (at?.often) {
      case "minutes":
        return [
          select(
            "How far apart",
            steady.map((each) => [
              String(each),
              each === 60 ? "An hour apart" : `${each} minutes apart`,
            ]),
            String(at.every),
            (every) => put({ often: "minutes", every: Number(every) }),
          ),
        ]
      case "once":
        return [date(at.date), time(at)]
      case "month": {
        const days = Array.from(
          { length: Math.max(mostDays, at.day) },
          (_, day) => day + 1,
        )
        return [
          select(
            "Day of the month",
            days
              .filter((day) => day <= mostDays || day === at.day)
              .map((day) => [String(day), `On the ${nth(day)}`]),
            String(at.day),
            (day) => {
              if (when?.often === "month") put({ ...when, day: Number(day) })
            },
          ),
          time(at),
        ]
      }
      case "days": {
        const week = make(
          "div",
          { className: "week" },
          ...[1, 2, 3, 4, 5, 6, 0].map(dayButton),
        )
        week.setAttribute("role", "group")
        week.setAttribute("aria-label", "Days")
        return [week, time(at)]
      }
      case "day":
      case "weekdays":
        return [time(at)]
      default:
        return []
    }
  }

  const row = make("div", { className: "row" })
  const fillRow = () => {
    const there = elsewhere(shown, here())
    row.replaceChildren(...parts(when), ...(there ? [make("p", {}, there)] : []))
    row.hidden = row.childElementCount === 0
  }
  const fill = () => {
    const own = when?.often === "own" ? [["own", "Its own schedule"] as const] : []
    const often = select(
      "When it starts",
      [...choices, ...own],
      when?.often ?? "press",
      (often) => {
        put(often === "press" ? undefined : whenPicked(often, when))
        fillRow()
        desk.endEdit()
      },
    )
    empty.hidden = true
    part.replaceChildren(often, row, empty)
    fillRow()
  }
  part.addEventListener("focusout", (event) => {
    if (!(event.relatedTarget instanceof Node && part.contains(event.relatedTarget)))
      desk.endEdit()
  })
  return stays(part, desk, () => {
    const { opened } = desk.state()
    const starts = opened?.form.starts
    if (part.hasChildNodes() && sameStarts(starts, shown)) return
    shown = starts
    when = starts && whenOf(starts)
    fill()
  })
}

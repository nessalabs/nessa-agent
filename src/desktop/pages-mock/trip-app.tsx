import { useEffect, useRef, useState, type CSSProperties } from "react"
import { Heart, Plus } from "lucide-react"
import "./trip-app.css"

interface Idea {
  readonly id: string
  readonly text: string
  readonly by: string
  readonly votes: readonly string[]
}

interface Day {
  readonly id: string
  readonly name: string
  readonly date: string
  readonly ideas: readonly Idea[]
}

interface Job {
  readonly id: string
  readonly text: string
  readonly by: string | null
}

const startDays: readonly Day[] = [
  {
    id: "fri",
    name: "Friday",
    date: "11 June",
    ideas: [
      { id: "a", text: "Drop bags in Alfama", by: "Saurav", votes: ["Maya", "Tom"] },
      {
        id: "b",
        text: "Sunset at Miradouro da Graça",
        by: "Maya",
        votes: ["Maya", "Saurav", "Tom"],
      },
    ],
  },
  {
    id: "sat",
    name: "Saturday",
    date: "12 June",
    ideas: [
      { id: "c", text: "Tram 28, before the queues", by: "Tom", votes: ["Tom"] },
      {
        id: "d",
        text: "Santo António street party",
        by: "Maya",
        votes: ["Maya", "Saurav", "Tom", "Priya"],
      },
      { id: "e", text: "Lunch at Time Out Market", by: "Priya", votes: ["Priya"] },
    ],
  },
  {
    id: "sun",
    name: "Sunday",
    date: "13 June",
    ideas: [
      { id: "f", text: "Pastéis de Belém", by: "Saurav", votes: ["Saurav", "Maya"] },
      { id: "g", text: "Train to Sintra", by: "Tom", votes: ["Tom", "Priya"] },
    ],
  },
]

const startJobs: readonly Job[] = [
  { id: "flat", text: "Flat in Alfama", by: "Maya" },
  { id: "flights", text: "Flights", by: "Saurav" },
  { id: "dinner", text: "Saturday dinner", by: null },
  { id: "airport", text: "Ride from the airport", by: null },
]

const inks: Readonly<Record<string, string>> = {
  Maya: "#d6336c",
  Tom: "#0b7a55",
  Priya: "#9a4dd6",
  Saurav: "#1f4fd1",
  Rita: "#a35a00",
  Ken: "#a35a00",
}

export const inkOf = (name: string) => inks[name] ?? "#a35a00"

const softInks: Readonly<Record<string, string>> = {
  Maya: "#ff8fb4",
  Tom: "#5fd3a6",
  Priya: "#c69bff",
  Saurav: "#8fb0ff",
  Ken: "#b4bfd4",
}

export const softInkOf = (name: string) => softInks[name] ?? "#ffb87a"

export function Face({ name, size = 22 }: { name: string; size?: number }) {
  return (
    <span
      className="trip-face"
      title={name}
      style={{ "--ink": inkOf(name), "--size": `${size}px` } as CSSProperties}
    >
      {name.slice(0, 1).toUpperCase()}
    </span>
  )
}

interface Spot {
  readonly x: number
  readonly y: number
}

const paths: Readonly<Record<string, readonly Spot[]>> = {
  Maya: [
    { x: 52, y: 34 },
    { x: 44, y: 52 },
    { x: 58, y: 58 },
    { x: 49, y: 40 },
  ],
  Tom: [
    { x: 76, y: 60 },
    { x: 82, y: 38 },
    { x: 72, y: 76 },
    { x: 86, y: 70 },
  ],
  Saurav: [
    { x: 24, y: 44 },
    { x: 30, y: 74 },
    { x: 18, y: 58 },
    { x: 26, y: 36 },
  ],
}

const pointer = "M5.5 5.5 L16.5 9.6 L11.4 11.4 L9.6 16.5 Z"

export function LiveCursor({ name, at }: { name: string; at: Spot }) {
  return (
    <span
      className="trip-cursor"
      aria-hidden="true"
      style={
        {
          "--ink": softInkOf(name),
          transform: `translate(${at.x}cqw, ${at.y}cqh)`,
        } as CSSProperties
      }
    >
      <svg width="22" height="22" viewBox="0 0 22 22">
        <path className="trip-cursor-edge" d={pointer} />
        <path className="trip-cursor-body" d={pointer} />
      </svg>
      <span>{name}</span>
    </span>
  )
}

export function TripApp({
  me,
  others,
  readOnly = false,
  frozen = false,
  total = false,
}: {
  me: string
  others: readonly string[]
  readOnly?: boolean
  frozen?: boolean
  total?: boolean
}) {
  const [days, setDays] = useState(startDays)
  const [jobs, setJobs] = useState(startJobs)
  const [typing, setTyping] = useState<{ day: string; by: string; text: string }>()
  const [tick, setTick] = useState(0)
  const moving = others.length > 0 && !frozen
  const next = useRef(0)

  useEffect(() => {
    if (!moving) return
    const timer = window.setInterval(() => setTick((now) => now + 1), 1700)
    return () => window.clearInterval(timer)
  }, [moving])

  useEffect(() => {
    if (!moving) return
    const by = others[0]
    if (by === undefined) return
    const line = "Fado night in Mouraria"
    let at = 0
    let timer = window.setTimeout(function type() {
      at += 1
      if (at <= line.length) {
        setTyping({ day: "fri", by, text: line.slice(0, at) })
        timer = window.setTimeout(type, 70)
        return
      }
      setTyping(undefined)
      setDays((now) => added(now, "fri", { id: "live", text: line, by, votes: [by] }))
      timer = window.setTimeout(
        () => setJobs((now) => claimed(now, "dinner", others[1] ?? by)),
        2600,
      )
    }, 2200)
    return () => window.clearTimeout(timer)
  }, [moving, others])

  const vote = (day: string, idea: string) => {
    if (readOnly) return
    setDays((now) =>
      now.map((each) =>
        each.id !== day
          ? each
          : {
              ...each,
              ideas: each.ideas.map((one) =>
                one.id !== idea
                  ? one
                  : {
                      ...one,
                      votes: one.votes.includes(me)
                        ? one.votes.filter((name) => name !== me)
                        : [...one.votes, me],
                    },
              ),
            },
      ),
    )
  }
  const add = (day: string, text: string) => {
    next.current += 1
    setDays((now) =>
      added(now, day, { id: `mine-${next.current}`, text, by: me, votes: [me] }),
    )
  }

  return (
    <div className="trip" data-read-only={readOnly || undefined}>
      <div className="trip-page">
        <header className="trip-head">
          <h1>Lisbon, June</h1>
          <p>Three days, four of us. Add ideas, vote, and pick what you’ll book.</p>
        </header>
        <div className="trip-days">
          {days.map((day) => (
            <section key={day.id} className="trip-day">
              <h2>
                {day.name} <span>{day.date}</span>
              </h2>
              <ul>
                {day.ideas.map((idea) => (
                  <li key={idea.id} data-new={idea.id === "live" || undefined}>
                    <Face name={idea.by} />
                    <span className="trip-idea">{idea.text}</span>
                    <button
                      type="button"
                      className="trip-vote"
                      aria-pressed={idea.votes.includes(me)}
                      aria-label={`Vote for ${idea.text}`}
                      disabled={readOnly}
                      onClick={() => vote(day.id, idea.id)}
                    >
                      <Heart />
                      {idea.votes.length}
                    </button>
                  </li>
                ))}
                {typing?.day === day.id ? (
                  <li className="trip-typing">
                    <Face name={typing.by} />
                    <span className="trip-idea">
                      {typing.text}
                      <i style={{ background: inkOf(typing.by) }} />
                    </span>
                  </li>
                ) : null}
              </ul>
              {readOnly ? null : (
                <AddIdea
                  label={`Add an idea for ${day.name}`}
                  onAdd={(text) => add(day.id, text)}
                />
              )}
            </section>
          ))}
        </div>
        <section className="trip-jobs">
          <h2>Who books what</h2>
          <ul>
            {jobs.map((job) => (
              <li key={job.id}>
                <span>{job.text}</span>
                {job.by ? (
                  <span className="trip-taken">
                    <Face name={job.by} />
                    {job.by === me ? "You" : job.by}
                  </span>
                ) : readOnly ? (
                  <span className="trip-open">Still open</span>
                ) : (
                  <button
                    type="button"
                    onClick={() => setJobs((now) => claimed(now, job.id, me))}
                  >
                    I’ll do it
                  </button>
                )}
              </li>
            ))}
          </ul>
          {total ? (
            <p className="trip-total">
              €312 each <span>· €1,248 for four</span>
            </p>
          ) : null}
        </section>
      </div>
      {others.length > 0 && !frozen ? (
        <div className="trip-cursors">
          {others.slice(0, 3).map((name, index) => {
            const path = paths[name] ?? paths["Tom"] ?? []
            const at = path[(tick + index) % path.length]
            return at ? <LiveCursor key={name} name={name} at={at} /> : null
          })}
        </div>
      ) : null}
    </div>
  )
}

function added(days: readonly Day[], day: string, idea: Idea): readonly Day[] {
  return days.map((each) =>
    each.id !== day || each.ideas.some((one) => one.id === idea.id)
      ? each
      : { ...each, ideas: [...each.ideas, idea] },
  )
}

function claimed(jobs: readonly Job[], id: string, by: string): readonly Job[] {
  return jobs.map((job) => (job.id === id && job.by === null ? { ...job, by } : job))
}

function AddIdea({ label, onAdd }: { label: string; onAdd: (text: string) => void }) {
  const [text, setText] = useState("")
  const send = () => {
    const trimmed = text.trim()
    if (trimmed === "") return
    onAdd(trimmed)
    setText("")
  }
  return (
    <div className="trip-add">
      <Plus />
      <input
        aria-label={label}
        placeholder="Add an idea"
        value={text}
        onChange={(event) => setText(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "Enter") send()
        }}
      />
    </div>
  )
}

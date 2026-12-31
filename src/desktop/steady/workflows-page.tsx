import { useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { PlanStepGlyph } from "@nessa-ui/react/plan-steps"
import { DesktopIcon } from "../ui/icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
} from "../ui/menu"
import { DraftList, Pick } from "./draft"
import * as run from "./run"

import "./steady.css"

const starts: readonly {
  readonly id: run.Starts
  readonly name: string
  readonly about: string
}[] = [
  { id: "picked", name: "When picked", about: "In a chat or on a task, by you" },
  {
    id: "tasks",
    name: "For new tasks here",
    about: "Agents draft from it by themselves",
  },
  { id: "time", name: "On a schedule", about: "On the days and at the time you set" },
]
const startOf = (flow: run.Flow) =>
  flow.starts === "time"
    ? `${run.daysWords(flow.days)}, ${flow.time}`
    : starts.find((each) => each.id === flow.starts)?.name

function Row({ flow, onOpen }: { flow: run.Flow; onOpen: () => void }) {
  const { steps, phase } = run.useRun(run.flowPlace(flow.id))
  return (
    <li>
      <button type="button" className="flows-row" onClick={onOpen}>
        <span className="flows-row-words">
          <b>{flow.name}</b>
          <small>{flow.about}</small>
        </span>
        <span className="flows-row-side">
          <span>{startOf(flow)}</span>
          <small>
            {phase === "drafting"
              ? "Drafting"
              : `${steps.length} ${steps.length === 1 ? "step" : "steps"}`}
          </small>
        </span>
      </button>
    </li>
  )
}

const week = ["M", "T", "W", "T", "F", "S", "S"]
const weekNames = [
  "Monday",
  "Tuesday",
  "Wednesday",
  "Thursday",
  "Friday",
  "Saturday",
  "Sunday",
]
function Schedule({ flow }: { flow: run.Flow }) {
  const [typed, setTyped] = useState(flow.time)
  const settle = () => {
    const time = run.asTime(typed) ?? flow.time
    setTyped(time)
    run.changeFlow(flow.id, { time })
  }
  return (
    <div className="flows-schedule">
      <div role="group" aria-label="Days">
        {week.map((letter, at) => {
          const day = at + 1
          const on = flow.days.includes(day)
          return (
            <button
              key={day}
              type="button"
              aria-label={weekNames[at]}
              aria-pressed={on}
              disabled={on && flow.days.length === 1}
              onClick={() =>
                run.changeFlow(flow.id, {
                  days: on
                    ? flow.days.filter((each) => each !== day)
                    : [...flow.days, day],
                })
              }
            >
              {letter}
            </button>
          )
        })}
      </div>
      <span>at</span>
      <input
        aria-label="Time"
        value={typed}
        onChange={(event) => setTyped(event.target.value)}
        onBlur={settle}
        onKeyDown={(event) => {
          if (event.key === "Enter") event.currentTarget.blur()
        }}
      />
      <span>in a new chat each time</span>
    </div>
  )
}

function Say({ place }: { place: run.Place }) {
  const [words, setWords] = useState("")
  const [told, setTold] = useState<{
    readonly text: string
    readonly before: readonly run.Step[]
  } | null>(null)
  const [busy, setBusy] = useState(false)
  return (
    <div className="flows-say">
      {busy ? (
        <p className="steady-working">Changing the steps</p>
      ) : told ? (
        <p className="flows-told" role="status">
          {told.text}
          <button
            type="button"
            onClick={() => {
              run.setSteps(place, told.before)
              setTold(null)
            }}
          >
            Undo
          </button>
        </p>
      ) : null}
      <form
        className="flows-new"
        onSubmit={(event) => {
          event.preventDefault()
          const said = words.trim()
          if (!said || busy) return
          setWords("")
          setBusy(true)
          setTimeout(() => {
            const before = run.runOf(place).steps
            setTold({ text: run.revise(place, said), before })
            setBusy(false)
          }, 900)
        }}
      >
        <input
          aria-label="Say what to change"
          placeholder="Say what to change, such as “ask me before the last step”"
          value={words}
          onChange={(event) => setWords(event.target.value)}
        />
        <Button
          type="submit"
          variant="inverse"
          size="28"
          disabled={!words.trim() || busy}
        >
          Change
        </Button>
      </form>
    </div>
  )
}

function Detail({ flow, onBack }: { flow: run.Flow; onBack: () => void }) {
  const place = run.flowPlace(flow.id)
  const now = run.useRun(place)
  return (
    <>
      <div className="flows-head">
        <button
          type="button"
          className="steady-more"
          aria-label="All workflows"
          onClick={onBack}
        >
          <DesktopIcon name="chevronLeft" size={16} />
        </button>
        <input
          className="flows-name"
          aria-label="Name"
          value={flow.name}
          onChange={(event) => run.changeFlow(flow.id, { name: event.target.value })}
        />
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <button type="button" className="steady-more" aria-label="More">
              <DesktopIcon name="moreHorizontal" size={16} />
            </button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end" sideOffset={6} className="steady-menu">
            <MenuItem
              onSelect={() => {
                onBack()
                run.removeFlow(flow.id)
              }}
            >
              <DesktopIcon name="delete" />
              Remove
            </MenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
        <Button
          variant="inverse"
          size="28"
          disabled={!now.steps.length}
          onClick={() => run.openInMock({ kind: "flow", name: flow.name })}
        >
          Use in a chat
        </Button>
      </div>
      <div className="flows-facts">
        <div className="flows-fact">
          <span>Used in</span>
          <Pick
            label="Used in"
            value={flow.everywhere ? "all" : "here"}
            options={[
              { id: "here", name: "This project", about: "Only shown here" },
              { id: "all", name: "All projects", about: "Shown in every project" },
            ]}
            onPick={(value) => run.changeFlow(flow.id, { everywhere: value === "all" })}
          />
        </div>
        <div className="flows-fact">
          <span>Starts</span>
          <Pick
            label="Starts"
            value={flow.starts}
            options={starts}
            onPick={(value) => run.changeFlow(flow.id, { starts: value })}
          />
        </div>
      </div>
      {flow.starts === "time" ? <Schedule flow={flow} /> : null}
      {now.phase === "drafting" ? (
        <p className="steady-working">Drafting the steps</p>
      ) : (
        <>
          <section className="flows-steps" aria-label="Steps">
            <DraftList place={place} />
          </section>
          <Say place={place} />
        </>
      )}
      {flow.runs.length ? (
        <section className="flows-group" aria-label="Last runs">
          <h2>Last runs</h2>
          <ul>
            {flow.runs.map((each) => (
              <li key={each.when} className="flows-run">
                <PlanStepGlyph className="size-4" status={each.ok ? "done" : "failed"} />
                <span>{each.where}</span>
                <small data-bad={!each.ok || undefined}>{each.how}</small>
                <small>{each.when}</small>
              </li>
            ))}
          </ul>
        </section>
      ) : null}
    </>
  )
}

export function WorkflowsPage() {
  const flows = run.useFlows()
  const [open, setOpen] = useState<string | null>(null)
  const [words, setWords] = useState("")
  const shown = flows.find((flow) => flow.id === open)
  const groups = [
    { name: "This project", flows: flows.filter((flow) => !flow.everywhere) },
    { name: "All projects", flows: flows.filter((flow) => flow.everywhere) },
  ]
  return (
    <div className="flows-page">
      <div className="flows-in">
        {shown ? (
          <Detail key={shown.id} flow={shown} onBack={() => setOpen(null)} />
        ) : (
          <>
            <div className="flows-head">
              <h1>Workflows</h1>
            </div>
            <form
              className="flows-new"
              onSubmit={(event) => {
                event.preventDefault()
                if (!words.trim()) return
                setOpen(run.newFlow(words.trim()))
                setWords("")
              }}
            >
              <input
                aria-label="Describe a new workflow"
                placeholder="Say how something should be done, and an agent drafts the steps"
                value={words}
                onChange={(event) => setWords(event.target.value)}
              />
              <Button type="submit" variant="inverse" size="28" disabled={!words.trim()}>
                Draft
              </Button>
            </form>
            {groups.map((group) =>
              group.flows.length ? (
                <section key={group.name} className="flows-group" aria-label={group.name}>
                  <h2>{group.name}</h2>
                  <ul>
                    {group.flows.map((flow) => (
                      <Row key={flow.id} flow={flow} onOpen={() => setOpen(flow.id)} />
                    ))}
                  </ul>
                </section>
              ) : null,
            )}
          </>
        )}
      </div>
    </div>
  )
}

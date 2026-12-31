import { useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { PlanStepGlyph } from "@nessa-ui/react/plan-steps"
import { DesktopIcon } from "../ui/icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
  MenuRadioGroup,
  MenuRadioItem,
} from "../ui/menu"
import * as run from "./run"
import { DraftList } from "./steady"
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
  { id: "time", name: "Weekdays at 9 AM", about: "In a chat of its own each time" },
]
const startOf = (flow: run.Flow) => starts.find((each) => each.id === flow.starts)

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
          <span>{startOf(flow)?.name}</span>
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

function Pick<T extends string>({
  label,
  value,
  options,
  onPick,
}: {
  label: string
  value: T
  options: readonly { readonly id: T; readonly name: string; readonly about: string }[]
  onPick: (value: T) => void
}) {
  return (
    <div className="flows-fact">
      <span>{label}</span>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <button type="button" className="flows-pick" aria-label={label}>
            {options.find((each) => each.id === value)?.name}
            <DesktopIcon name="chevronDown" size={12} />
          </button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="start" sideOffset={6} className="steady-menu">
          <MenuRadioGroup value={value} onValueChange={(next) => onPick(next as T)}>
            {options.map((each) => (
              <MenuRadioItem key={each.id} value={each.id}>
                <span className="desktop-composer-base-words">
                  <span>{each.name}</span>
                  <small>{each.about}</small>
                </span>
              </MenuRadioItem>
            ))}
          </MenuRadioGroup>
        </DropdownMenuContent>
      </DropdownMenu>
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
        <Pick
          label="Used in"
          value={flow.everywhere ? "all" : "here"}
          options={[
            { id: "here", name: "This project", about: "Only shown here" },
            { id: "all", name: "All projects", about: "Shown in every project" },
          ]}
          onPick={(value) => run.changeFlow(flow.id, { everywhere: value === "all" })}
        />
        <Pick
          label="Starts"
          value={flow.starts}
          options={starts}
          onPick={(value) => run.changeFlow(flow.id, { starts: value })}
        />
      </div>
      {now.phase === "drafting" ? (
        <p className="steady-working">Drafting the steps</p>
      ) : (
        <section className="steady-card flows-steps" aria-label="Steps">
          <DraftList place={place} />
        </section>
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

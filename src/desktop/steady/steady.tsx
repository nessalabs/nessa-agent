import { Fragment, useEffect, useRef, useState, type ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { PlanStepGlyph } from "@nessa-ui/react/plan-steps"
import {
  ComposerTray,
  ComposerTrayItems,
  ComposerTrayRow,
  TrayPanel,
  TrayPill,
} from "@nessa-ui/react/composer-tray"
import { DesktopIcon } from "../ui/icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuCheckboxItem,
  MenuItem,
  MenuLabel,
  MenuRadioGroup,
  MenuRadioItem,
  MenuSeparator,
} from "../ui/menu"
import { AgentProse } from "../workspace/ui/transcript/rich-text"
import { ToolSteps } from "../workspace/ui/transcript/tool-steps"
import * as run from "./run"
import "./steady.css"

const kinds: readonly {
  readonly by: run.Proof["by"]
  readonly name: string
  readonly about: string
  readonly make: () => run.Proof
}[] = [
  {
    by: "command",
    name: "A command says so",
    about: "Nessa runs it and reads the result",
    make: () => ({ by: "command", what: "pnpm test", want: "passes" }),
  },
  {
    by: "file",
    name: "A file is there",
    about: "Nessa looks for it",
    make: () => ({ by: "file", what: "notes/result.md" }),
  },
  {
    by: "you",
    name: "You say yes",
    about: "The steps wait for you",
    make: () => ({ by: "you" }),
  },
  {
    by: "second",
    name: "Another agent says yes",
    about: "It sees the work, not the chat",
    make: () => ({ by: "second", what: "Another agent" }),
  },
  {
    by: "agent",
    name: "The agent says so",
    about: "Nothing is checked",
    make: () => ({ by: "agent" }),
  },
]
const icons = {
  command: "terminal",
  file: "file",
  you: "needsYou",
  second: "agentLooks",
  agent: "comment",
} as const

function Glyph({ state }: { state: run.StepState }) {
  return (
    <PlanStepGlyph
      className="size-4"
      status={state === "checking" ? "in_progress" : state}
    />
  )
}

function ProofTag({ step, went }: { step: run.Step; went: run.Went }) {
  const words =
    went.state === "done" || went.state === "skipped"
      ? (went.proof ?? "")
      : went.state === "checking"
        ? step.done.by === "you"
          ? "Waiting for your yes"
          : "Checking…"
        : run.proofWords(step.done)
  return (
    <span
      className="steady-proof"
      data-by={went.state === "skipped" ? "agent" : step.done.by}
      data-state={went.state}
    >
      <DesktopIcon name={icons[step.done.by]} size={12} />
      <span>{words}</span>
    </span>
  )
}

const Skill = ({ name }: { name: string }) => <span className="steady-skill">{name}</span>

function DoneMenu({ place, step }: { place: run.Place; step: run.Step }) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <button
          type="button"
          className="steady-proof steady-proof-pick"
          data-by={step.done.by}
          aria-label={`Done when: ${run.proofWords(step.done)}`}
        >
          <DesktopIcon name={icons[step.done.by]} size={12} />
          <span>{run.proofWords(step.done)}</span>
          <DesktopIcon name="chevronDown" size={11} />
        </button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" sideOffset={6} className="steady-menu">
        <MenuLabel>This step is done when</MenuLabel>
        <MenuRadioGroup
          value={step.done.by}
          onValueChange={(by) => {
            const kind = kinds.find((each) => each.by === by)
            if (kind) run.changeStep(place, step.id, { done: kind.make() })
          }}
        >
          {kinds.map((kind) => (
            <MenuRadioItem key={kind.by} value={kind.by}>
              <DesktopIcon name={icons[kind.by]} />
              <span className="desktop-composer-base-words">
                <span>{kind.name}</span>
                <small>{kind.about}</small>
              </span>
            </MenuRadioItem>
          ))}
        </MenuRadioGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

function BackTo({
  place,
  steps,
  step,
  fixed,
}: {
  place: run.Place
  steps: readonly run.Step[]
  step: run.Step
  fixed?: boolean
}) {
  const to = steps.findIndex((each) => each.id === step.back?.to)
  if (!step.back || to < 0) return null
  const words = (
    <>
      <DesktopIcon name="refresh" size={12} />
      If not, back to step {to + 1}, up to {step.back.most} times
    </>
  )
  if (fixed) return <p className="steady-back">{words}</p>
  return (
    <div className="steady-back">
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <button type="button" className="steady-proof steady-proof-pick">
            {words}
            <DesktopIcon name="chevronDown" size={11} />
          </button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="start" sideOffset={6} className="steady-menu">
          <MenuLabel>If this step isn’t done</MenuLabel>
          <MenuRadioGroup
            value={step.back.to}
            onValueChange={(id) => run.setBack(place, step.id, id || null)}
          >
            {steps.slice(0, steps.indexOf(step)).map((each, at) => (
              <MenuRadioItem key={each.id} value={each.id}>
                Back to {at + 1}, {each.text}
              </MenuRadioItem>
            ))}
            <MenuRadioItem value="">Only do this step again</MenuRadioItem>
          </MenuRadioGroup>
        </DropdownMenuContent>
      </DropdownMenu>
    </div>
  )
}

function DraftRow({
  place,
  step,
  at,
  of,
}: {
  place: run.Place
  step: run.Step
  at: number
  of: number
}) {
  const field = useRef<HTMLInputElement>(null)
  const { steps } = run.useRun(place)
  useEffect(() => {
    if (step.text === "") field.current?.focus()
  }, [step.text])
  return (
    <li className="steady-row steady-row-draft" data-beside={step.beside || undefined}>
      <span className="steady-number">{at + 1}</span>
      <input
        ref={field}
        className="steady-field"
        aria-label={`Step ${at + 1}`}
        placeholder="What should happen?"
        value={step.text}
        onChange={(event) => run.changeStep(place, step.id, { text: event.target.value })}
        onKeyDown={(event) => {
          if (event.key === "Enter") {
            event.preventDefault()
            run.addStep(place)
          }
        }}
      />
      {step.skill ? <Skill name={step.skill} /> : null}
      <DoneMenu place={place} step={step} />
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <button
            type="button"
            className="steady-more"
            aria-label={`More for step ${at + 1}`}
          >
            <DesktopIcon name="moreHorizontal" size={14} />
          </button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" sideOffset={6} className="steady-menu">
          <MenuCheckboxItem
            checked={step.beside === true}
            disabled={at === 0}
            onCheckedChange={(beside) =>
              run.changeStep(place, step.id, { beside: beside === true })
            }
          >
            At the same time as the one before
          </MenuCheckboxItem>
          <MenuCheckboxItem
            checked={step.skill === "research"}
            onCheckedChange={(on) =>
              run.changeStep(place, step.id, {
                skill: on === true ? "research" : undefined,
              })
            }
          >
            Use the skill “research”
          </MenuCheckboxItem>
          <MenuCheckboxItem
            checked={step.skill === "code-review"}
            onCheckedChange={(on) =>
              run.changeStep(place, step.id, {
                skill: on === true ? "code-review" : undefined,
              })
            }
          >
            Use the skill “code-review”
          </MenuCheckboxItem>
          <MenuCheckboxItem
            checked={step.back !== undefined}
            disabled={at === 0 || step.done.by === "agent"}
            onCheckedChange={(on) =>
              run.setBack(
                place,
                step.id,
                on === true ? (steps[at - 1]?.id ?? null) : null,
              )
            }
          >
            Go back a step if it isn’t done
          </MenuCheckboxItem>
          <MenuSeparator />
          <MenuItem disabled={at === 0} onSelect={() => run.moveStep(place, step.id, -1)}>
            <DesktopIcon name="moveUp" />
            Move up
          </MenuItem>
          <MenuItem
            disabled={at === of - 1}
            onSelect={() => run.moveStep(place, step.id, 1)}
          >
            <DesktopIcon name="moveDown" />
            Move down
          </MenuItem>
          <MenuItem disabled={!step.text.trim()} onSelect={() => run.keepBlock(step)}>
            <DesktopIcon name="add" />
            Keep as a block
          </MenuItem>
          <MenuItem onSelect={() => run.removeStep(place, step.id)}>
            <DesktopIcon name="delete" />
            Remove
          </MenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      <BackTo place={place} steps={steps} step={step} />
    </li>
  )
}

function Blocks({ place }: { place: run.Place }) {
  return run.blocksFor(place).map((group) => (
    <Fragment key={group.name}>
      <MenuSeparator />
      <MenuLabel>{group.name}</MenuLabel>
      {group.blocks.map((block) => (
        <MenuItem key={block.name} onSelect={() => run.addBlock(place, block)}>
          <DesktopIcon name={icons[block.step.done.by]} />
          {block.name}
        </MenuItem>
      ))}
    </Fragment>
  ))
}

function AddStep({ place }: { place: run.Place }) {
  const own = useRef(false)
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <button type="button" className="steady-add">
          <DesktopIcon name="add" size={14} />
          Add a step
        </button>
      </DropdownMenuTrigger>
      <DropdownMenuContent
        align="start"
        sideOffset={6}
        className="steady-menu"
        onCloseAutoFocus={(event) => {
          if (own.current) event.preventDefault()
          own.current = false
        }}
      >
        <MenuItem
          onSelect={() => {
            own.current = true
            setTimeout(() => run.addStep(place), 60)
          }}
        >
          <DesktopIcon name="edit" />
          Write your own
        </MenuItem>
        <Blocks place={place} />
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

export function DraftList({ place }: { place: run.Place }) {
  const now = run.useRun(place)
  return (
    <>
      <ol className="steady-list">
        {now.steps.map((step, at) => (
          <DraftRow
            key={step.id}
            place={place}
            step={step}
            at={at}
            of={now.steps.length}
          />
        ))}
      </ol>
      <AddStep place={place} />
    </>
  )
}

function Inspect({
  place,
  step,
  now,
}: {
  place: run.Place
  step: run.Step
  now: run.Run
}) {
  const went = run.wentOf(now, step)
  const over = went.state === "done" || went.state === "skipped"
  return (
    <div className="steady-inspect">
      <dl>
        <dt>Done when</dt>
        <dd>{run.proofWords(step.done)}</dd>
        {over ? (
          <>
            <dt>What was seen</dt>
            <dd>{went.proof}</dd>
          </>
        ) : null}
        {went.note ? (
          <>
            <dt>Last try</dt>
            <dd>{went.note}</dd>
          </>
        ) : null}
        {went.tries > 0 ? (
          <>
            <dt>Tries</dt>
            <dd>{went.tries}</dd>
          </>
        ) : null}
        {went.took > 0 ? (
          <>
            <dt>Time</dt>
            <dd>{went.took * 2} min</dd>
          </>
        ) : null}
      </dl>
      {now.held && now.phase !== "limit" && now.phase !== "closed" ? (
        <div className="steady-inspect-acts">
          {over || went.state === "failed" ? (
            <Button variant="outline" size="24" onClick={() => run.again(place, step.id)}>
              Go on from here again
            </Button>
          ) : null}
          {over || !run.current(now).includes(step) ? null : (
            <Button variant="outline" size="24" onClick={() => run.mine(place, step.id)}>
              I did this myself
            </Button>
          )}
          {over ? null : (
            <Button variant="plain" size="24" onClick={() => run.skip(place, step.id)}>
              Skip this step
            </Button>
          )}
        </div>
      ) : null}
    </div>
  )
}

export function StepsList({
  place,
  inspectable = true,
}: {
  place: run.Place
  inspectable?: boolean
}) {
  const now = run.useRun(place)
  const [open, setOpen] = useState<string | null>(null)
  return (
    <ol className="steady-list">
      {run.groups(now.steps).flatMap((group) =>
        group.map((step, at) => {
          const went = run.wentOf(now, step)
          const isOpen = open === step.id
          return (
            <li
              key={step.id}
              data-state={went.state}
              data-together={
                group.length > 1
                  ? at === 0
                    ? "first"
                    : at === group.length - 1
                      ? "last"
                      : "mid"
                  : undefined
              }
            >
              <button
                type="button"
                className="steady-row"
                disabled={!inspectable}
                aria-expanded={inspectable ? isOpen : undefined}
                onClick={() => setOpen(isOpen ? null : step.id)}
              >
                <Glyph state={went.state} />
                <span className="steady-text">{step.text}</span>
                {step.skill ? <Skill name={step.skill} /> : null}
                {now.held ? <ProofTag step={step} went={went} /> : null}
              </button>
              {now.phase === "draft" ? (
                <BackTo fixed place={place} steps={now.steps} step={step} />
              ) : null}
              {isOpen ? <Inspect place={place} step={step} now={now} /> : null}
            </li>
          )
        }),
      )}
    </ol>
  )
}

function standing(now: run.Run): {
  words: string
  tone: "live" | "attention" | "done" | "quiet"
  glyph: run.StepState
} {
  const step = run.openStep(now)
  if (now.phase === "done")
    return {
      words: now.held ? "All steps done" : "The agent says it’s done",
      tone: "done",
      glyph: "done",
    }
  if (now.phase === "limit")
    return { words: "Waits for the limit, 4:10 PM", tone: "quiet", glyph: "pending" }
  if (now.phase === "closed")
    return { words: "Nessa was closed", tone: "quiet", glyph: "pending" }
  if (now.phase === "you")
    return { words: "Waits for your yes", tone: "attention", glyph: "pending" }
  if (now.phase === "stuck")
    return { words: "Can’t get past this step", tone: "attention", glyph: "failed" }
  const together = run
    .current(now)
    .filter((each) => ["in_progress", "checking"].includes(run.wentOf(now, each).state))
  return {
    words:
      together.length > 1
        ? `${together.length} steps at the same time`
        : (step?.text ?? "Steps"),
    tone: "live",
    glyph: "in_progress",
  }
}

export function StepsPill({ sessionId }: { sessionId: string }) {
  const place = run.placeOf(sessionId)
  return place ? <Pill place={place} /> : null
}
function Pill({ place }: { place: run.Place }) {
  const now = run.useRun(place)
  const [open, setOpen] = useState<string | null>(null)
  if (now.phase === "draft" || now.phase === "drafting") return null
  const { words, tone, glyph } = standing(now)
  return (
    <ComposerTray
      className="workspace-tray"
      data-workspace-tray=""
      open={open}
      onOpenChange={setOpen}
    >
      <ComposerTrayRow>
        <ComposerTrayItems label="This chat">
          <TrayPill
            value="steps"
            version={now.name ?? "steps"}
            opens
            state={tone}
            icon={<Glyph state={glyph} />}
            count={`${run.settledCount(now)}/${now.steps.length}`}
            removeLabel="Remove steps from tray"
          >
            {words}
          </TrayPill>
        </ComposerTrayItems>
      </ComposerTrayRow>
      <TrayPanel
        value="steps"
        title={now.held ? (now.name ?? "Steps") : "The agent’s own list"}
        count={`${run.settledCount(now)} of ${now.steps.length}`}
      >
        <StepsList place={place} />
      </TrayPanel>
    </ComposerTray>
  )
}

function Ask({ place, now }: { place: run.Place; now: run.Run }) {
  const step = run.openStep(now)
  if (!step) return null
  if (now.phase === "you")
    return (
      <div className="steady-ask" role="group" aria-label="Your yes is needed">
        <p>
          <b>Go on with this?</b> The next step starts only after your yes.
        </p>
        <span>
          <Button variant="plain" size="28" onClick={() => run.answerPlan(place, false)}>
            Do it differently
          </Button>
          <Button variant="inverse" size="28" onClick={() => run.answerPlan(place, true)}>
            Yes, go on
          </Button>
        </span>
      </div>
    )
  if (now.phase === "stuck")
    return (
      <div className="steady-ask" role="group" aria-label="A step can’t be done">
        <p>
          <b>Step {run.numberOf(now, step.id)} doesn’t get past its check.</b> Three
          tries, then the steps stop and ask you.
        </p>
        <span>
          <Button variant="plain" size="28" onClick={() => run.skip(place, step.id)}>
            Skip it
          </Button>
          <Button variant="inverse" size="28" onClick={() => run.retry(place)}>
            Try again
          </Button>
        </span>
      </div>
    )
  if (now.phase === "limit")
    return (
      <div className="steady-ask" data-quiet role="status">
        <p>
          <b>The agent’s limit is used up until 4:10 PM.</b> The steps wait and go on by
          themselves.
        </p>
      </div>
    )
  if (now.phase === "closed")
    return (
      <div className="steady-ask" data-quiet role="status">
        <p>
          <b>Nessa is closed.</b> The steps are kept.
        </p>
      </div>
    )
  return null
}

function LineView({
  line,
  now,
  chapters,
}: {
  line: run.Line
  now: run.Run
  chapters: boolean
}) {
  if (line.kind === "you")
    return (
      <div className="workspace-message" data-role="user">
        <div className="workspace-bubble">
          <p>{line.text}</p>
        </div>
      </div>
    )
  if (line.kind === "agent")
    return (
      <div className="workspace-message" data-role="agent">
        <div className="workspace-message-body">
          {line.tools ? (
            <ToolSteps
              settled
              steps={line.tools.map((label) => {
                const [first = "", ...rest] = label.split(" ")
                return {
                  kind: "step" as const,
                  step: "run" as const,
                  label: first,
                  detail: rest.join(" "),
                }
              })}
            />
          ) : null}
          <AgentProse text={line.text} />
        </div>
      </div>
    )
  if (line.kind === "note") return <p className="steady-note">{line.text}</p>
  const step = now.steps.find((each) => each.id === line.step)
  return (
    <p className="steady-mark" data-ok={line.ok || undefined} data-by={line.by}>
      <Glyph state={line.ok ? "done" : "failed"} />
      <span className="steady-mark-text">
        {chapters ? (line.ok ? "Done" : "Not done yet") : step?.text}
      </span>
      <span className="steady-mark-proof">
        {line.out ?? (line.text === step?.text ? "The agent says so" : line.text)}
      </span>
    </p>
  )
}

function Working({ now }: { now: run.Run }) {
  if (now.phase !== "going") return null
  const live = run
    .current(now)
    .filter((step) => ["in_progress", "checking"].includes(run.wentOf(now, step).state))
  const one = live[0]
  if (!one) return null
  const checking = run.wentOf(now, one).state === "checking"
  return (
    <p className="steady-working">
      {checking
        ? `Checking: ${run.proofWords(one.done)}`
        : live.map((step) => step.text).join(" and ")}
    </p>
  )
}

function Over({ place, now }: { place: run.Place; now: run.Run }) {
  if (now.phase !== "done") return null
  const checked = now.steps.filter(
    (step) => run.wentOf(now, step).state === "done" && step.done.by !== "agent",
  ).length
  const skipped = now.steps.filter(
    (step) => run.wentOf(now, step).state === "skipped",
  ).length
  return (
    <div className="steady-ask" data-quiet>
      <p>
        {now.held ? (
          <>
            <b>All {now.steps.length} steps are through.</b>{" "}
            {checked ? `${checked} with proof` : "Nothing was checked, the agent says so"}
            {skipped ? `, ${skipped} skipped by you` : ""}.
          </>
        ) : (
          <>
            <b>The agent says it’s done.</b> Nothing was checked.
          </>
        )}
      </p>
      {now.held && now.drafted ? (
        <span>
          <Button
            variant="outline"
            size="28"
            disabled={now.saved}
            onClick={() => run.save(place)}
          >
            {now.saved ? "Saved" : "Save these steps"}
          </Button>
        </span>
      ) : null}
    </div>
  )
}

export function StepsInChat({ sessionId }: { sessionId: string }) {
  const place = run.placeOf(sessionId)
  return place ? <Feed place={place} /> : null
}

function PlanCard({ place }: { place: run.Place }) {
  const now = run.useRun(place)
  const [editing, setEditing] = useState(false)
  return (
    <section className="steady-card" aria-label="Draft of the steps">
      {editing ? (
        <DraftList place={place} />
      ) : (
        <StepsList place={place} inspectable={false} />
      )}
      <footer>
        <Button variant="plain" size="28" onClick={() => setEditing(!editing)}>
          {editing ? "Done editing" : "Edit"}
        </Button>
        <span className="steady-gap" />
        <Button variant="plain" size="28" onClick={() => run.go(place, false)}>
          Just go
        </Button>
        <Button
          variant="inverse"
          size="28"
          disabled={!now.steps.length}
          onClick={() => run.go(place, true)}
        >
          Keep to these steps
        </Button>
      </footer>
    </section>
  )
}

function ChangeAsk({ place, now }: { place: run.Place; now: run.Run }) {
  const step = now.steps.find((each) => each.id === now.change)
  if (!step) return null
  return (
    <div className="steady-ask" role="group" aria-label="Change the steps">
      <p>
        <b>Leave out step {run.numberOf(now, step.id)}?</b> {step.text}
      </p>
      <span>
        <Button variant="plain" size="28" onClick={() => run.settleChange(place, false)}>
          Keep it
        </Button>
        <Button variant="inverse" size="28" onClick={() => run.settleChange(place, true)}>
          Leave it out
        </Button>
      </span>
    </div>
  )
}

function Told({
  place,
  now,
  frozen,
}: {
  place: run.Place
  now: run.Run
  frozen?: boolean
}) {
  if (now.held && now.phase !== "draft" && now.phase !== "drafting" && now.steps.length)
    return <Chapters place={place} now={now} frozen={frozen} />
  return (
    <>
      {now.log.map((line, at) => (
        <LineView key={at} line={line} now={now} chapters={false} />
      ))}
    </>
  )
}

function Feed({ place }: { place: run.Place }) {
  const now = run.useRun(place)
  const end = useRef<HTMLDivElement>(null)
  const count = now.log.length
  const phase = now.phase
  useEffect(() => {
    if (count > 0) end.current?.scrollIntoView({ block: "end", behavior: "smooth" })
  }, [count, phase])
  const chapters =
    now.held && now.steps.length > 0 && phase !== "draft" && phase !== "drafting"
  return (
    <div className="steady-feed">
      {now.past.map((each, at) => (
        <Told key={at} place={place} now={each} frozen />
      ))}
      <Told place={place} now={now} />
      {phase === "drafting" ? <p className="steady-working">Drafting the steps</p> : null}
      {phase === "draft" && now.drafted && !now.reply ? <PlanCard place={place} /> : null}
      {now.reply ? <p className="steady-working">Answering you</p> : null}
      <ChangeAsk place={place} now={now} />
      {chapters ? null : <Working now={now} />}
      <Over place={place} now={now} />
      <div ref={end} className="steady-end" />
    </div>
  )
}

function Chapters({
  place,
  now,
  frozen,
}: {
  place: run.Place
  now: run.Run
  frozen?: boolean
}) {
  const [flipped, setFlipped] = useState<Readonly<Record<string, boolean>>>({})
  const first = now.log.findIndex((line) => line.step !== null)
  const opening = now.log.filter(
    (line, at) => line.step === null && (first < 0 || at < first),
  )
  const after = now.log.filter(
    (line, at) => line.step === null && first >= 0 && at > first,
  )
  const live = run.current(now)
  return (
    <>
      {opening.map((line, at) => (
        <LineView key={at} line={line} now={now} chapters />
      ))}
      <ol className="steady-chapters">
        {now.steps.map((step, at) => {
          const went = run.wentOf(now, step)
          const isLive = live.includes(step)
          const open = flipped[step.id] ?? isLive
          const lines = now.log.filter((line) => line.step === step.id)
          const empty = went.state === "pending"
          return (
            <li
              key={step.id}
              className="steady-chapter"
              data-state={went.state}
              data-open={(open && !empty) || undefined}
            >
              <button
                type="button"
                className="steady-row"
                disabled={empty}
                aria-expanded={empty ? undefined : open}
                onClick={() => setFlipped({ ...flipped, [step.id]: !open })}
              >
                <Glyph state={went.state} />
                <span className="steady-number">{at + 1}</span>
                <span className="steady-text">{step.text}</span>
                {step.skill ? <Skill name={step.skill} /> : null}
                <ProofTag step={step} went={went} />
              </button>
              {open && !empty ? (
                <div className="steady-chapter-body">
                  {lines.map((line, index) => (
                    <LineView key={index} line={line} now={now} chapters />
                  ))}
                  {went.state === "in_progress" && now.phase === "going" ? (
                    <p className="steady-working">Working on it</p>
                  ) : null}
                  {went.state === "checking" && now.phase === "going" ? (
                    <p className="steady-working">
                      Checking: {run.proofWords(step.done)}
                    </p>
                  ) : null}
                  {!frozen && run.openStep(now) === step ? (
                    <Ask place={place} now={now} />
                  ) : null}
                  {frozen ? null : went.state === "done" || went.state === "skipped" ? (
                    <p className="steady-acts">
                      <button type="button" onClick={() => run.again(place, step.id)}>
                        Go on from here again
                      </button>
                    </p>
                  ) : now.phase === "going" ? (
                    <p className="steady-acts">
                      <button type="button" onClick={() => run.skip(place, step.id)}>
                        Skip this step
                      </button>
                    </p>
                  ) : null}
                </div>
              ) : null}
            </li>
          )
        })}
      </ol>
      {after.map((line, at) => (
        <LineView key={`after-${at}`} line={line} now={now} chapters />
      ))}
    </>
  )
}

export function StepsChip({ sessionId }: { sessionId: string }) {
  return run.placeOf(sessionId) === "ahead" ? <Chip /> : null
}
function Chip() {
  const now = run.useRun("ahead")
  const flows = run.useFlows()
  const busy = now.drafted
    ? now.phase !== "done"
    : now.phase !== "draft" && now.phase !== "done"
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <button
          type="button"
          className="desktop-chip desktop-composer-base"
          disabled={busy}
          aria-label={`Steps: ${now.name ?? "none"}`}
        >
          <DesktopIcon name="steps" />
          <span>{now.name ?? "No steps"}</span>
          {busy ? null : <DesktopIcon name="chevronDown" size={12} />}
        </button>
      </DropdownMenuTrigger>
      <DropdownMenuContent
        side="top"
        align="start"
        sideOffset={6}
        className="steady-menu"
      >
        <MenuRadioGroup
          value={now.name ?? ""}
          onValueChange={(name) => run.choose("ahead", name || null)}
        >
          <MenuRadioItem value="">
            <span className="desktop-composer-base-words">
              <span>No steps</span>
              <small>The agent decides how to go about it</small>
            </span>
          </MenuRadioItem>
          <MenuRadioItem value={run.draftFirst}>
            <span className="desktop-composer-base-words">
              <span>{run.draftFirst}</span>
              <small>You see the agent’s steps before anything starts</small>
            </span>
          </MenuRadioItem>
          <MenuSeparator />
          {flows.map((way) => (
            <MenuRadioItem key={way.name} value={way.name}>
              <span className="desktop-composer-base-words">
                <span>{way.name}</span>
                <small>{way.about}</small>
              </span>
            </MenuRadioItem>
          ))}
        </MenuRadioGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

export function StepsSheet({ sessionId }: { sessionId: string }) {
  return run.placeOf(sessionId) === "ahead" ? <Sheet /> : null
}
function Sheet() {
  const now = run.useRun("ahead")
  if (now.phase !== "draft" || now.drafted || !now.steps.length) return null
  return (
    <section className="steady-card steady-sheet" aria-label="Steps for this message">
      <header>
        <b>{now.name}</b>
        <span className="steady-gap" />
        <button
          type="button"
          className="steady-more"
          aria-label="No steps"
          onClick={() => run.choose("ahead", null)}
        >
          <DesktopIcon name="close" size={13} />
        </button>
      </header>
      <DraftList place="ahead" />
      <footer>
        <label className="steady-every">
          <input
            type="checkbox"
            checked={now.every}
            onChange={(event) => run.setEvery("ahead", event.target.checked)}
          />
          For every message in this chat
        </label>
      </footer>
    </section>
  )
}

export function TaskSteps() {
  const now = run.useRun("task")
  const [open, setOpen] = useState<string | null>(null)
  const [editing, setEditing] = useState(false)
  const drafting = now.phase === "drafting"
  const draft = now.phase === "draft"
  const count = run.settledCount(now)
  const row = (step: run.Step): ReactNode => {
    const went = run.wentOf(now, step)
    const isOpen = open === step.id
    return (
      <div
        key={step.id}
        className="steady-node"
        data-state={went.state}
        data-waits={(went.state === "checking" && step.done.by === "you") || undefined}
      >
        <button
          type="button"
          className="steady-node-face"
          aria-expanded={isOpen}
          onClick={() => setOpen(isOpen ? null : step.id)}
        >
          <Glyph state={went.state} />
          <span className="steady-node-words">
            <span className="steady-text">
              {step.text}
              {step.skill ? <Skill name={step.skill} /> : null}
            </span>
            <ProofTag step={step} went={went} />
          </span>
        </button>
        {now.phase === "you" && step === run.openStep(now) ? (
          <div className="steady-node-words-said">
            <AgentProse text={step.says} />
          </div>
        ) : null}
        {(now.phase === "you" || now.phase === "stuck") && step === run.openStep(now) ? (
          <div className="steady-node-ask">
            <Ask place="task" now={now} />
          </div>
        ) : null}
        {isOpen ? <Inspect place="task" step={step} now={now} /> : null}
      </div>
    )
  }
  return (
    <section className="steady-task" aria-label="Steps">
      <header>
        <h3>Steps</h3>
        <span className="steady-count nessa-count">
          {drafting
            ? ""
            : draft
              ? now.steps.length
                ? "A draft, nothing has started"
                : "Drafted when somebody takes this task"
              : `${count} of ${now.steps.length}`}
        </span>
        <span className="steady-gap" />
        {draft && now.steps.length ? (
          <>
            <Button variant="plain" size="28" onClick={() => setEditing(!editing)}>
              {editing ? "Done editing" : "Edit"}
            </Button>
            <Button
              variant="inverse"
              size="28"
              onClick={() => {
                setEditing(false)
                run.go("task", true)
              }}
            >
              Keep to these steps
            </Button>
          </>
        ) : null}
      </header>
      {drafting ? <p className="steady-working">Drafting the steps</p> : null}
      {editing && draft ? (
        <DraftList place="task" />
      ) : (
        <ol className="steady-thread">
          {run.groups(now.steps).map((group) => {
            const states = group.map((step) => run.wentOf(now, step).state)
            const lit = states.every((state) => state === "done" || state === "skipped")
              ? "done"
              : states.some((state) => state !== "pending")
                ? "live"
                : "ahead"
            return (
              <li
                key={group[0]?.id}
                data-lit={lit}
                data-together={group.length > 1 || undefined}
              >
                {group.map(row)}
              </li>
            )
          })}
        </ol>
      )}
      {now.phase === "limit" || now.phase === "closed" ? (
        <Ask place="task" now={now} />
      ) : null}
      <Over place="task" now={now} />
      {now.steps.length && !draft && now.phase !== "done" ? (
        <p className="steady-foot">
          The task can be marked done once every step is through or you skipped it.
        </p>
      ) : null}
    </section>
  )
}

export function KeepToSteps({
  on,
  onChange,
}: {
  on: boolean
  onChange: (on: boolean) => void
}) {
  return (
    <button
      type="button"
      className="issues-chip steady-keep"
      aria-pressed={on}
      title="The agent drafts steps first and has to keep to them"
      onClick={() => onChange(!on)}
    >
      <DesktopIcon name={on ? "check" : "steps"} />
      Keep to steps
    </button>
  )
}

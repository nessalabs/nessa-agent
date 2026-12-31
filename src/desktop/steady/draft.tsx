import { useEffect, useRef, useState, type DragEvent, type ReactNode } from "react"
import { DesktopIcon } from "../ui/icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuRadioGroup,
  MenuRadioItem,
} from "../ui/menu"
import * as run from "./run"

const kinds: readonly {
  readonly id: run.Proof["by"]
  readonly name: string
  readonly about: string
  readonly make: () => run.Proof
}[] = [
  {
    id: "command",
    name: "A command",
    about: "Nessa runs it and reads the result",
    make: () => ({ by: "command", what: "pnpm test", want: "passes" }),
  },
  {
    id: "file",
    name: "A file is there",
    about: "Nessa looks for it",
    make: () => ({ by: "file", what: "notes/result.md" }),
  },
  {
    id: "you",
    name: "You say yes",
    about: "It waits for you",
    make: () => ({ by: "you" }),
  },
  {
    id: "second",
    name: "Another agent agrees",
    about: "It sees the work, not the chat",
    make: () => ({ by: "second", what: "Another agent" }),
  },
  {
    id: "agent",
    name: "The agent says so",
    about: "Nothing is checked",
    make: () => ({ by: "agent" }),
  },
]

export function Pick<T extends string>({
  label,
  value,
  options,
  onPick,
}: {
  label: string
  value: T
  options: readonly { readonly id: T; readonly name: string; readonly about?: string }[]
  onPick: (value: T) => void
}) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <button type="button" className="flows-pick" aria-label={label}>
          <span>{options.find((each) => each.id === value)?.name}</span>
          <DesktopIcon name="chevronDown" size={12} />
        </button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start" sideOffset={6} className="steady-menu">
        <MenuRadioGroup value={value} onValueChange={(next) => onPick(next as T)}>
          {options.map((each) => (
            <MenuRadioItem key={each.id} value={each.id}>
              <span className="desktop-composer-base-words">
                <span>{each.name}</span>
                {each.about ? <small>{each.about}</small> : null}
              </span>
            </MenuRadioItem>
          ))}
        </MenuRadioGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

const loopPart = (steps: readonly run.Step[], at: number) => {
  for (const [end, step] of steps.entries()) {
    const from = steps.findIndex((each) => each.id === step.back?.to)
    if (from < 0 || from >= end || at < from || at > end) continue
    return at === from ? "first" : at === end ? "last" : "mid"
  }
  return undefined
}
export const hasLoop = (steps: readonly run.Step[]) =>
  steps.some((_, at) => loopPart(steps, at) !== undefined)

export function Loop({ steps, at }: { steps: readonly run.Step[]; at: number }) {
  const part = loopPart(steps, at)
  return part ? <span className="steady-loop" data-part={part} aria-hidden /> : null
}

export function BackTo({ steps, step }: { steps: readonly run.Step[]; step: run.Step }) {
  const to = steps.find((each) => each.id === step.back?.to)
  if (!step.back || !to) return null
  return (
    <p className="steady-back">
      If not, back to “{to.text}”, up to {step.back.most} times
    </p>
  )
}

export function Who({ step }: { step: run.Step }) {
  const words = run.whoWords(step)
  return words ? <span className="steady-who">{` ${words}`}</span> : null
}

const Setting = ({ label, children }: { label: string; children: ReactNode }) => (
  <>
    <span className="steady-setting">{label}</span>
    <span className="steady-choice">{children}</span>
  </>
)

function Settings({
  place,
  steps,
  step,
  at,
}: {
  place: run.Place
  steps: readonly run.Step[]
  step: run.Step
  at: number
}) {
  const { done } = step
  const before = steps[at - 1]
  return (
    <div className="steady-settings">
      <Setting label="Who">
        <Pick
          label="Who"
          value={step.who ?? "same"}
          options={[
            { id: "same", name: "The chat’s agent", about: "It knows what was said" },
            {
              id: run.freshAgent,
              name: "A new agent",
              about: "It sees the work, not the chat",
            },
            ...run.savedAgents,
          ]}
          onPick={(who) =>
            run.changeStep(
              place,
              step.id,
              run.asWho(step, who === "same" ? undefined : who),
            )
          }
        />
      </Setting>
      <Setting label="Model">
        <Pick
          label="Model"
          value={step.model ?? "same"}
          options={[
            {
              id: "same",
              name:
                step.who && step.who !== run.freshAgent
                  ? "The agent’s own"
                  : "Same as the chat",
            },
            ...run.modelsFor(step.who).map(({ id, name }) => ({ id, name })),
          ]}
          onPick={(model) =>
            run.changeStep(place, step.id, {
              model: model === "same" ? undefined : model,
            })
          }
        />
      </Setting>
      <Setting label="Done when">
        <Pick
          label="Done when"
          value={done.by}
          options={kinds}
          onPick={(by) => {
            const kind = kinds.find((each) => each.id === by)
            if (kind) run.changeStep(place, step.id, { done: kind.make() })
          }}
        />
        {done.by === "command" || done.by === "file" ? (
          <input
            className="steady-exact"
            aria-label={done.by === "file" ? "File" : "Command"}
            spellCheck={false}
            value={done.what}
            onChange={(event) =>
              run.changeStep(place, step.id, {
                done: { ...done, what: event.target.value },
              })
            }
          />
        ) : null}
        {done.by === "command" ? (
          <Pick
            label="Result"
            value={done.want === "fails" ? "fails" : "passes"}
            options={[
              { id: "passes", name: "passes" },
              { id: "fails", name: "fails" },
            ]}
            onPick={(want) => run.changeStep(place, step.id, { done: { ...done, want } })}
          />
        ) : null}
      </Setting>
      {done.by !== "agent" && at > 0 ? (
        <Setting label="If not">
          <Pick
            label="If not"
            value={step.back?.to ?? "same"}
            options={[
              { id: "same", name: "Do this step again" },
              ...steps
                .slice(0, at)
                .map((each) => ({ id: each.id, name: `Back to “${each.text}”` })),
            ]}
            onPick={(to) => run.setBack(place, step.id, to === "same" ? null : to)}
          />
          <span className="steady-aside">up to 3 times, then it asks you</span>
        </Setting>
      ) : null}
      {before ? (
        <Setting label="Starts">
          <Pick
            label="Starts"
            value={step.beside ? "with" : "after"}
            options={[
              { id: "after", name: `After “${before.text}”` },
              { id: "with", name: `Together with “${before.text}”` },
            ]}
            onPick={(when) => run.changeStep(place, step.id, { beside: when === "with" })}
          />
        </Setting>
      ) : null}
      <span />
      <span className="steady-acts steady-settings-acts">
        <button type="button" onClick={() => run.keepBlock(step)}>
          Keep for other workflows
        </button>
        <button type="button" onClick={() => run.removeStep(place, step.id)}>
          Remove
        </button>
      </span>
    </div>
  )
}

function NewRow({
  place,
  at,
  onClose,
}: {
  place: run.Place
  at: number
  onClose: () => void
}) {
  const [words, setWords] = useState("")
  const field = useRef<HTMLInputElement>(null)
  useEffect(() => field.current?.focus(), [])
  const blocks = run
    .blocksFor(place)
    .filter((block) => block.name.toLowerCase().includes(words.trim().toLowerCase()))
  const asked = /(?:^|\s)@([^@]*)$/.exec(words)?.[1]?.toLowerCase()
  const agents =
    asked === undefined
      ? []
      : run.savedAgents.filter(
          (each) =>
            each.name.toLowerCase().startsWith(asked) &&
            each.name.toLowerCase() !== asked.trim(),
        )
  const add = () => {
    if (words.trim()) run.addWritten(place, words)
    setWords("")
  }
  return (
    <div className="steady-new">
      <div className="steady-row">
        <span className="steady-number">{at + 1}</span>
        <input
          ref={field}
          className="steady-field"
          aria-label="New step"
          placeholder="What should happen?"
          value={words}
          onChange={(event) => setWords(event.target.value)}
          onBlur={() => {
            add()
            onClose()
          }}
          onKeyDown={(event) => {
            if (event.key === "Escape") {
              event.stopPropagation()
              setWords("")
              onClose()
            }
            if (event.key !== "Enter") return
            event.preventDefault()
            if (words.trim()) add()
            else onClose()
          }}
        />
      </div>
      {agents.length ? (
        <div className="steady-offers">
          {agents.map((each) => (
            <button
              key={each.id}
              type="button"
              onMouseDown={(event) => event.preventDefault()}
              onClick={() => setWords(words.replace(/@[^@]*$/, `@${each.name} `))}
            >
              @{each.name}
            </button>
          ))}
        </div>
      ) : blocks.length ? (
        <div className="steady-offers">
          {blocks.map((block) => (
            <button
              key={block.name}
              type="button"
              onMouseDown={(event) => event.preventDefault()}
              onClick={() => {
                run.addBlock(place, block)
                setWords("")
                onClose()
              }}
            >
              {block.name}
            </button>
          ))}
        </div>
      ) : null}
    </div>
  )
}

export function DraftList({ place }: { place: run.Place }) {
  const { steps } = run.useRun(place)
  const [open, setOpen] = useState<string | null>(null)
  const [writing, setWriting] = useState(false)
  const [dragged, setDragged] = useState<string | null>(null)
  const [over, setOver] = useState<number | null>(null)
  const from = steps.findIndex((step) => step.id === dragged)
  const dropAt = (event: DragEvent<HTMLLIElement>, at: number) => {
    const box = event.currentTarget.getBoundingClientRect()
    return event.clientY > box.top + box.height / 2 ? at + 1 : at
  }
  const letGo = () => {
    setDragged(null)
    setOver(null)
  }
  return (
    <>
      <ol className="steady-list steady-draft" data-loops={hasLoop(steps) || undefined}>
        {steps.map((step, at) => {
          const isOpen = open === step.id
          return (
            <li
              key={step.id}
              draggable={!isOpen}
              data-open={isOpen || undefined}
              data-beside={step.beside || undefined}
              data-dragged={dragged === step.id || undefined}
              data-drop={
                from < 0 || over === from || over === from + 1
                  ? undefined
                  : over === at
                    ? "before"
                    : over === steps.length && at === steps.length - 1
                      ? "after"
                      : undefined
              }
              onDragStart={(event) => {
                event.dataTransfer.effectAllowed = "move"
                event.dataTransfer.setData("text/plain", step.text)
                setDragged(step.id)
              }}
              onDragOver={(event) => {
                if (!dragged) return
                event.preventDefault()
                setOver(dropAt(event, at))
              }}
              onDrop={(event) => {
                if (!dragged) return
                event.preventDefault()
                run.placeStep(place, dragged, dropAt(event, at))
                letGo()
              }}
              onDragEnd={letGo}
            >
              <Loop steps={steps} at={at} />
              {isOpen ? (
                <div className="steady-row">
                  <button
                    type="button"
                    className="steady-number"
                    aria-label={`Close step ${at + 1}`}
                    aria-expanded
                    onClick={() => setOpen(null)}
                  >
                    {at + 1}
                  </button>
                  <input
                    className="steady-field"
                    aria-label={`Step ${at + 1}`}
                    value={step.text}
                    onChange={(event) =>
                      run.changeStep(place, step.id, { text: event.target.value })
                    }
                    onKeyDown={(event) => {
                      if (event.key !== "Enter" && event.key !== "Escape") return
                      event.preventDefault()
                      event.stopPropagation()
                      setOpen(null)
                    }}
                  />
                  <button
                    type="button"
                    className="steady-more"
                    aria-label="Close"
                    onClick={() => setOpen(null)}
                  >
                    <DesktopIcon name="chevronUp" size={14} />
                  </button>
                </div>
              ) : (
                <button
                  type="button"
                  className="steady-row"
                  aria-expanded={false}
                  aria-keyshortcuts="Alt+ArrowUp Alt+ArrowDown"
                  onClick={() => setOpen(step.id)}
                  onKeyDown={(event) => {
                    if (!event.altKey) return
                    if (event.key === "ArrowUp") run.placeStep(place, step.id, at - 1)
                    if (event.key === "ArrowDown") run.placeStep(place, step.id, at + 2)
                  }}
                >
                  <span className="steady-number">{at + 1}</span>
                  <span className="steady-text">
                    {step.text}
                    <Who step={step} />
                  </span>
                  <span className="steady-when">
                    {step.done.by === "agent" ? "" : run.proofWords(step.done)}
                  </span>
                </button>
              )}
              {isOpen ? (
                <Settings place={place} steps={steps} step={step} at={at} />
              ) : (
                <BackTo steps={steps} step={step} />
              )}
            </li>
          )
        })}
      </ol>
      {writing ? (
        <NewRow place={place} at={steps.length} onClose={() => setWriting(false)} />
      ) : (
        <button type="button" className="steady-add" onClick={() => setWriting(true)}>
          <DesktopIcon name="add" size={14} />
          Add a step
        </button>
      )}
    </>
  )
}

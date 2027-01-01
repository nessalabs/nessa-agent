import { useEffect, useRef, useState } from "react"
import type { DefinitionFieldFate, DefinitionSource } from "../model/found"
import { Button } from "@nessa-ui/react/button"
import { Dialog, DialogClose } from "@nessa-ui/react/dialog"
import { agentChoice } from "../../../../onboarding/model/onboarding"
import { AgentMark } from "../../../../onboarding/ui/agent-mark"
import { DesktopIcon } from "../../../ui/icons"
import { titleOf } from "../model/definition"
import {
  fieldsThatChange,
  missingSkills,
  skillsFirst,
  withItsSkills,
  type Addable,
  type OnComputer,
} from "../model/found"
import { lookOf } from "../model/look"
import { problemWords, refusalWords } from "../model/refusal-words"
import { Face } from "./art"
import { useSaved } from "./definitions-context"

const toolOf = (source: DefinitionSource) => agentChoice(source)?.name ?? source

const folderOf = (source: DefinitionSource) =>
  source === "shared" ? "The shared .agents folder" : `${toolOf(source)}’s folder`

const fates: Readonly<Record<DefinitionFieldFate, string>> = {
  same: "Stays the same",
  changed: "Written Nessa’s way",
  kept_aside: "Kept, but Nessa doesn’t use it",
  dropped: "Left out",
}

export function FoundStrip({ found, onOpen }: { found: OnComputer; onOpen: () => void }) {
  const { addable, unusable, unread } = found
  if (addable.length + unusable.length + unread.length === 0) return null
  return (
    <button type="button" className="defs-found" onClick={onOpen}>
      {addable.length > 0 ? (
        <span className="defs-pile">
          {addable.slice(0, 4).map((item) => (
            <Face key={item.id} kind={item.kind} look={lookOf(item)} size={30} />
          ))}
        </span>
      ) : null}
      <b>
        {addable.length > 0
          ? `${addable.length} more on this computer`
          : "Some on this computer can’t be added"}
      </b>
      <DesktopIcon name="chevronRight" size={16} />
    </button>
  )
}

function FoundRow({
  item,
  among,
  failure,
  isAdding,
  onAdd,
}: {
  item: Addable
  among: readonly Addable[]
  failure: string | undefined
  isAdding: boolean
  onAdd: () => void
}) {
  const [isWide, setWide] = useState(false)
  const title = titleOf(item.name)
  const fields = fieldsThatChange(item)
  const missing = missingSkills(item, among)
  const { leftOut, standing } = item.ready
  const tells = fields.length > 0 || leftOut > 0
  const trouble =
    failure ??
    (missing.length > 0
      ? `Needs ${missing.map(({ name }) => `“${titleOf(name)}”`).join(", ")}, which isn’t here.`
      : undefined)
  return (
    <li data-found={item.id}>
      <Face kind={item.kind} look={lookOf(item)} size={36} />
      <span>
        <b>{title}</b>
        {trouble ? (
          <small className="defs-trouble" role={failure ? "alert" : undefined}>
            {trouble}
          </small>
        ) : (
          <small title={folderOf(item.source)}>
            {item.source === "shared" ? null : (
              <AgentMark id={item.source} name={toolOf(item.source)} />
            )}
            <span>{item.ready.description}</span>
          </small>
        )}
      </span>
      {tells ? (
        <Button
          variant="ghost"
          size="28"
          aria-expanded={isWide}
          onClick={() => setWide(!isWide)}
        >
          What changes
        </Button>
      ) : null}
      <Button
        variant="secondary"
        size="28"
        aria-label={standing === "changed" ? `Update ${title}` : `Add ${title}`}
        disabled={isAdding || missing.length > 0}
        onClick={onAdd}
      >
        {standing === "changed" ? "Update" : "Add"}
      </Button>
      {isWide ? (
        <dl className="defs-fates">
          {fields.map(({ field, fate }) => (
            <div key={field}>
              <dt>{field}</dt>
              <dd>{fates[fate]}</dd>
            </div>
          ))}
          {leftOut > 0 ? (
            <div>
              <dt>{leftOut === 1 ? "1 file" : `${leftOut} files`}</dt>
              <dd>Hidden or not text, left out</dd>
            </div>
          ) : null}
        </dl>
      ) : null}
    </li>
  )
}

export function FoundDialog({
  found,
  onLookAgain,
  onClose,
}: {
  found: OnComputer
  onLookAgain: () => Promise<void>
  onClose: () => void
}) {
  const { gateway, desk, tell } = useSaved()
  const [failures, setFailures] = useState<ReadonlyMap<string, string>>(new Map())
  const [left, setLeft] = useState(0)
  const [isAdding, setAdding] = useState(false)
  const stopped = useRef(false)
  const { addable, unusable, unread } = found
  const usable = addable.filter((item) => missingSkills(item, addable).length === 0)

  const add = async (items: readonly Addable[]) => {
    const failed = new Map<string, string>()
    setFailures(failed)
    let toGo = items.length
    setAdding(true)
    setLeft(toGo)
    for (const item of items) {
      if (stopped.current) break
      const answer = await gateway.add(item, `From ${folderOf(item.source)}`)
      if (!answer.ok) failed.set(item.id, refusalWords(answer.why, answer.problem))
      if (stopped.current) tell(`${titleOf(item.name)} could not be added`, answer)
      toGo -= 1
      setLeft(toGo)
    }
    await Promise.all([desk.readAgain(), onLookAgain()])
    setAdding(false)
    setFailures(failed)
    const isDone = failed.size === 0 && items.length === addable.length
    if (isDone && !stopped.current) onClose()
  }
  useEffect(() => {
    stopped.current = false
    return () => void (stopped.current = true)
  }, [])
  const close = () => {
    stopped.current = true
    onClose()
  }

  return (
    <Dialog
      open
      size="lg"
      onOpenChange={(open) => !open && close()}
      title="On this computer"
      footer={
        <>
          <DialogClose asChild>
            <Button variant="ghost">Done</Button>
          </DialogClose>
          {usable.length > 0 ? (
            <Button disabled={isAdding} onClick={() => void add(skillsFirst(usable))}>
              {isAdding ? `Adding, ${left} to go` : `Add all ${usable.length}`}
            </Button>
          ) : null}
        </>
      }
    >
      <ul role="list" className="defs-bring">
        {addable.map((item) => (
          <FoundRow
            key={item.id}
            item={item}
            among={addable}
            failure={failures.get(item.id)}
            isAdding={isAdding}
            onAdd={() => void add(withItsSkills(item, addable))}
          />
        ))}
        {unusable.map(({ id, kind, problem }) => (
          <li key={id} data-found={id} data-unusable>
            <span className="defs-blank" aria-hidden="true">
              <DesktopIcon name="failed" size={18} />
            </span>
            <span>
              <b>
                {titleOf(id.slice(id.lastIndexOf("/") + 1).replace(/\.(md|toml)$/, ""))}
              </b>
              <small>
                {kind === "agent" ? "Agent" : "Skill"}. {problemWords(problem)}
              </small>
            </span>
          </li>
        ))}
      </ul>
      {unread.length > 0 ? (
        <p className="defs-trouble">
          {unread.map((source) => folderOf(source)).join(" and ")} could not be read in
          full.
        </p>
      ) : null}
    </Dialog>
  )
}

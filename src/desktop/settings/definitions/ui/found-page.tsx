import { useEffect, useRef, useState } from "react"
import type { DefinitionFieldFate, DefinitionSource } from "../model/found"
import { Button } from "@nessa-ui/react/button"
import { PageHeader } from "@nessa-ui/react/page-header"
import { SearchField } from "@nessa-ui/react/search-field"
import { agentChoice } from "../../../../onboarding/model/onboarding"
import { AgentMark } from "../../../../onboarding/ui/agent-mark"
import { DesktopIcon } from "../../../ui/icons"
import { settingsHeadingId } from "../../ui/settings-controls"
import { titleOf, type DefinitionKind } from "../model/definition"
import {
  allWithSkills,
  byPublisher,
  fieldsThatChange,
  foundOf,
  missingSkills,
  withItsSkills,
  type Addable,
  type OnComputer,
} from "../model/found"
import { matches } from "../model/listing"
import { lookOf } from "../model/look"
import { problemWords, refusalWords } from "../model/refusal-words"
import { Face } from "./art"
import { useSaved } from "./definitions-context"
import { ToList } from "./hero"

const toolOf = (source: DefinitionSource) => agentChoice(source)?.name ?? source

const folderOf = (source: DefinitionSource) =>
  source === "shared" ? "The shared .agents folder" : `${toolOf(source)}’s folder`

const fates: Readonly<Record<DefinitionFieldFate, string>> = {
  same: "Stays the same",
  changed: "Written Nessa’s way",
  kept_aside: "Kept, but Nessa doesn’t use it",
  dropped: "Left out",
}

const kindNames: Readonly<Record<DefinitionKind, string>> = {
  agent: "Agents",
  skill: "Skills",
}

const publisherName = (publisher: string | undefined) =>
  publisher === undefined
    ? "Others"
    : publisher.includes(".")
      ? publisher
      : titleOf(publisher)

const counted = (kind: DefinitionKind, count: number) =>
  `${count} ${kind}${count === 1 ? "" : "s"}`

export function FoundStrips({
  found,
  onOpen,
}: {
  found: OnComputer
  onOpen: (kind: DefinitionKind) => void
}) {
  const strips = (["agent", "skill"] as const).flatMap((kind) => {
    const own = foundOf(found, kind)
    return own ? [{ kind, addable: own.addable }] : []
  })
  if (strips.length === 0) return null
  return (
    <div className="defs-founds">
      {strips.map(({ kind, addable }) => (
        <button
          key={kind}
          type="button"
          className="defs-found"
          data-more={kind}
          onClick={() => onOpen(kind)}
        >
          {addable.length > 0 ? (
            <span className="defs-pile">
              {addable.slice(0, 3).map((item) => (
                <Face key={item.id} kind={item.kind} look={lookOf(item)} size={30} />
              ))}
            </span>
          ) : null}
          <b>
            {addable.length > 0 ? counted(kind, addable.length) : kindNames[kind]} on this
            computer
          </b>
          <DesktopIcon name="chevronRight" size={16} />
        </button>
      ))}
    </div>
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
  const brought = withItsSkills(item, among).slice(0, -1)
  const { leftOut, standing } = item.ready
  const tells = fields.length > 0 || leftOut > 0 || brought.length > 0
  const trouble =
    failure ??
    (missing.length > 0
      ? `Needs ${missing.map(({ name }) => `“${titleOf(name)}”`).join(", ")}, which isn’t here.`
      : undefined)
  return (
    <li data-found={item.id}>
      <Face kind={item.kind} look={lookOf(item)} size={40} />
      <span>
        <b>{title}</b>
        {trouble ? (
          <small className="defs-trouble" role={failure ? "alert" : undefined}>
            {trouble}
          </small>
        ) : (
          <small title={item.ready.description}>
            {item.source === "shared" ? null : (
              <AgentMark id={item.source} name={toolOf(item.source)} />
            )}
            <span>{item.ready.description}</span>
          </small>
        )}
      </span>
      <div className="defs-adds">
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
      </div>
      {isWide ? (
        <dl className="defs-fates">
          {brought.map(({ id, name }) => (
            <div key={id}>
              <dt>{titleOf(name)}</dt>
              <dd>Skill, added with it</dd>
            </div>
          ))}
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

const worthASearch = 10

function useStuck() {
  const pinned = useRef<HTMLDivElement>(null)
  useEffect(() => {
    const bar = pinned.current
    const scroller = bar?.closest(".settings-scroll")
    if (!bar || !scroller) return
    const update = () => {
      const { top } = bar.getBoundingClientRect()
      const isStuck =
        scroller.scrollTop > 0 && top <= scroller.getBoundingClientRect().top
      bar.toggleAttribute("data-stuck", isStuck)
    }
    update()
    scroller.addEventListener("scroll", update, { passive: true })
    return () => scroller.removeEventListener("scroll", update)
  }, [])
  return pinned
}

export function FoundPage({
  kind,
  found,
  onLookAgain,
  onList,
}: {
  kind: DefinitionKind
  found: OnComputer
  onLookAgain: () => Promise<void>
  onList: () => void
}) {
  const { gateway, desk, tell } = useSaved()
  const [failures, setFailures] = useState<ReadonlyMap<string, string>>(new Map())
  const [left, setLeft] = useState(0)
  const [isAdding, setAdding] = useState(false)
  const [words, setWords] = useState("")
  const stopped = useRef(false)
  const among = found.addable
  const own = foundOf(found, kind)
  const { addable = [], unusable = [], unread = [] } = own ?? {}
  const [hasSearch] = useState(addable.length > worthASearch)
  const shown = addable.filter(({ name, ready }) =>
    matches(words, { name, description: ready.description }),
  )
  const canAdd = (item: Addable) => missingSkills(item, among).length === 0
  const usable = shown.filter(canAdd)
  const groups = byPublisher(shown)
  const isGrouped = addable.some(({ origin }) => origin !== undefined)
  const pinned = useStuck()

  const add = async (items: readonly Addable[]) => {
    const failed = new Map<string, string>()
    const asked = allWithSkills(items, among)
    setFailures(failed)
    let toGo = asked.length
    setAdding(true)
    setLeft(toGo)
    for (const item of asked) {
      if (stopped.current) break
      const answer = await gateway.add(item, `From ${folderOf(item.source)}`)
      if (!answer.ok) failed.set(item.id, refusalWords(answer.why, answer.problem))
      if (stopped.current || item.kind !== kind)
        tell(`${titleOf(item.name)} could not be added`, answer)
      toGo -= 1
      setLeft(toGo)
    }
    await Promise.all([desk.readAgain(), onLookAgain()])
    setAdding(false)
    setFailures(failed)
    const isDone = failed.size === 0 && items.length === addable.length
    if (isDone && !stopped.current) onList()
  }
  useEffect(() => {
    stopped.current = false
    return () => void (stopped.current = true)
  }, [])

  return (
    <div className="defs-away">
      <ToList onList={onList} />
      <div ref={pinned} className="defs-pinned">
        <PageHeader
          title={`${kindNames[kind]} on this computer`}
          titleProps={{ id: settingsHeadingId }}
          actions={
            usable.length > 1 ? (
              <Button size="sm" disabled={isAdding} onClick={() => void add(usable)}>
                {isAdding ? `Adding, ${left} to go` : `Add all ${usable.length}`}
              </Button>
            ) : null
          }
        />
        {hasSearch ? (
          <SearchField
            aria-label={`Search ${kindNames[kind].toLowerCase()} on this computer`}
            placeholder="Search"
            value={words}
            onValueChange={(typed) => {
              setWords(typed)
              pinned.current?.closest(".settings-scroll")?.scrollTo?.(0, 0)
            }}
          />
        ) : null}
      </div>
      {shown.length > 0 ? (
        groups.map(({ publisher, items }) => {
          const ready = items.filter(canAdd)
          const name = publisherName(publisher)
          return (
            <section key={publisher ?? ""} className="defs-has" data-publisher={name}>
              {isGrouped ? (
                <header>
                  <h3>
                    {name}
                    <small>{items.length}</small>
                  </h3>
                  {ready.length > 1 ? (
                    <Button
                      variant="ghost"
                      size="28"
                      aria-label={`Add all ${ready.length} from ${name}`}
                      disabled={isAdding}
                      onClick={() => void add(ready)}
                    >
                      Add all
                    </Button>
                  ) : null}
                </header>
              ) : null}
              <ul role="list" className="defs-bring defs-panel">
                {items.map((item) => (
                  <FoundRow
                    key={item.id}
                    item={item}
                    among={among}
                    failure={failures.get(item.id)}
                    isAdding={isAdding}
                    onAdd={() => void add([item])}
                  />
                ))}
              </ul>
            </section>
          )
        })
      ) : words ? (
        <p className="defs-empty">Nothing matches.</p>
      ) : null}
      {unusable.length > 0 && !words ? (
        <section className="defs-has">
          <h3>Can’t be added</h3>
          <ul role="list" className="defs-bring defs-panel">
            {unusable.map(({ id, problem }) => (
              <li key={id} data-found={id} data-unusable>
                <span className="defs-blank" aria-hidden="true">
                  <DesktopIcon name="failed" size={18} />
                </span>
                <span>
                  <b>
                    {titleOf(
                      id.slice(id.lastIndexOf("/") + 1).replace(/\.(md|toml)$/, ""),
                    )}
                  </b>
                  <small>{problemWords(problem)}</small>
                </span>
              </li>
            ))}
          </ul>
        </section>
      ) : null}
      {unread.length > 0 ? (
        <p className="defs-trouble">
          {unread.map((source) => folderOf(source)).join(" and ")} could not be read in
          full.
        </p>
      ) : null}
      {!own ? <p className="defs-empty">Nothing more to add.</p> : null}
    </div>
  )
}

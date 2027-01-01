import { useEffect, useRef, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { SearchField } from "@nessa-ui/react/search-field"
import { hasSkill, sameRef, titleOf, type Ref, type Saved } from "../model/definition"
import { matches } from "../model/listing"
import { lookOf } from "../model/look"
import { focusIsLost } from "../../ui/use-page-focus"
import { Face } from "./art"
import { useSaved } from "./definitions-context"
import { useGiveSkill } from "./runs"

const atFirst = 8
const worthASearch = 10

export function SkillsOfAgent({
  item,
  onOpen,
}: {
  item: Saved
  onOpen: (ref: Ref) => void
}) {
  const { all, busy } = useSaved()
  const give = useGiveSkill()
  const [words, setWords] = useState("")
  const [isWhole, setWhole] = useState(false)
  const skills = all.filter((each) => each.kind === "skill" && !each.archived)
  const hits = skills.filter((skill) => matches(words, skill))
  const own = (item.runs?.skills ?? [])
    .map(({ name }) => ({ kind: "skill" as const, name }))
    .map((ref) => all.find((each) => sameRef(each, ref)) ?? ref)
    .filter((skill) => words === "" || matches(words, { description: "", ...skill }))
  const list = useRef<HTMLDivElement>(null)
  const pressed = useRef<string>(undefined)
  useEffect(() => {
    if (busy || pressed.current === undefined) return
    const button = '[data-slot="button"]'
    const row = `[data-skill="${pressed.current}"] ${button}`
    const next = (place: string) => list.current?.querySelector<HTMLElement>(place)
    if (focusIsLost()) (next(row) ?? next(`input, ${button}`) ?? list.current)?.focus()
    pressed.current = undefined
  }, [busy, item.runs])
  const others = item.archived
    ? []
    : hits.filter((skill) => !hasSkill(item.runs, skill.name))
  const shown = isWhole || words ? others : others.slice(0, atFirst)
  const rows = (some: readonly (Ref & Partial<Saved>)[], action: "Add" | "Remove") => (
    <ul role="list" className="defs-bring defs-panel">
      {some.map((skill) => (
        <li key={skill.name} data-skill={skill.name}>
          <Face kind="skill" look={lookOf(skill, skill.look)} size={36} />
          <span>
            <button
              type="button"
              disabled={skill.latest === undefined}
              onClick={() => onOpen(skill)}
            >
              {titleOf(skill.name)}
            </button>
            {skill.latest === undefined || skill.archived ? (
              <small>{skill.archived ? "Put away" : "Not saved anymore"}</small>
            ) : null}
          </span>
          {item.archived ? null : (
            <Button
              variant={action === "Add" ? "secondary" : "ghost"}
              size="28"
              aria-label={`${action} ${titleOf(skill.name)}`}
              disabled={busy}
              onClick={() => {
                pressed.current = skill.name
                give(item, skill.name)
              }}
            >
              {action}
            </Button>
          )}
        </li>
      ))}
    </ul>
  )
  return (
    <div ref={list} className="defs-has" tabIndex={-1}>
      {skills.length > worthASearch ? (
        <SearchField
          aria-label="Search skills"
          placeholder="Search"
          value={words}
          onValueChange={setWords}
        />
      ) : null}
      {own.length > 0 ? rows(own, "Remove") : null}
      {shown.length > 0 ? (
        <>
          {own.length > 0 ? <h3>Add</h3> : null}
          {rows(shown, "Add")}
        </>
      ) : null}
      {shown.length < others.length ? (
        <Button
          variant="ghost"
          size="28"
          className="defs-all"
          onClick={() => setWhole(true)}
        >
          Show all {others.length}
        </Button>
      ) : null}
      {own.length + others.length === 0 ? (
        <p className="defs-empty">{words ? "Nothing matches." : "No skills yet."}</p>
      ) : null}
    </div>
  )
}

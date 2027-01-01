import { useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { SearchField } from "@nessa-ui/react/search-field"
import { hasSkill, titleOf, type Ref, type Saved } from "../model/definition"
import { matches } from "../model/listing"
import { lookOf } from "../model/look"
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
  const own = hits.filter((skill) => hasSkill(item.runs, skill.name))
  const others = item.archived
    ? []
    : hits.filter((skill) => !hasSkill(item.runs, skill.name))
  const shown = isWhole || words ? others : others.slice(0, atFirst)
  const rows = (some: readonly Saved[], action: "Add" | "Remove") => (
    <ul role="list" className="defs-bring defs-panel">
      {some.map((skill) => (
        <li key={skill.name}>
          <Face kind="skill" look={lookOf(skill, skill.look)} size={36} />
          <span>
            <button type="button" onClick={() => onOpen(skill)}>
              {titleOf(skill.name)}
            </button>
          </span>
          {item.archived ? null : (
            <Button
              variant={action === "Add" ? "secondary" : "ghost"}
              size="28"
              aria-label={`${action} ${titleOf(skill.name)}`}
              disabled={busy}
              onClick={() => give(item, skill.name)}
            >
              {action}
            </Button>
          )}
        </li>
      ))}
    </ul>
  )
  return (
    <div className="defs-has">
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

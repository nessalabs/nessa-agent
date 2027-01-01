import type { ReactNode } from "react"
import type { DefinitionKind, DefinitionSkill } from "../model/definition"
import { DesktopIcon } from "../../../ui/icons"
import { tooltip } from "../../../ui/tooltip"
import { settingsHeadingId } from "../../ui/settings-controls"
import { sameRef, titleOf, type Ref } from "../model/definition"
import { lookOf, type Look } from "../model/look"
import { follow, Plate, Someone, tint } from "./art"
import { useSaved } from "./definitions-context"

const shownSkills = 3

function Skill({
  name,
  onOpen,
}: {
  name: string
  onOpen: ((ref: Ref) => void) | undefined
}) {
  const { all } = useSaved()
  const ref: Ref = { kind: "skill", name }
  const saved = all.find((each) => sameRef(each, ref))
  const title = titleOf(name)
  return (
    <button
      type="button"
      aria-label={`Open ${title}`}
      disabled={!saved || !onOpen}
      {...tooltip(title)}
      onClick={() => onOpen?.(ref)}
    >
      <Plate look={lookOf(ref, saved?.look)} size={54} />
    </button>
  )
}

export function ToList({ onList }: { onList: (() => void) | undefined }) {
  return (
    <nav className="defs-crumb" aria-label="Agents and skills">
      <button type="button" disabled={!onList} onClick={onList}>
        <DesktopIcon name="chevronLeft" size={14} />
        Agents and skills
      </button>
    </nav>
  )
}

export function Hero({
  kind,
  name,
  look,
  description,
  skills,
  onList,
  onOpen,
  onSkills,
  children,
}: {
  kind: DefinitionKind
  name: string
  look: Look
  description: string
  skills: readonly DefinitionSkill[]
  onList: (() => void) | undefined
  onOpen: ((ref: Ref) => void) | undefined
  onSkills: (() => void) | undefined
  children?: ReactNode
}) {
  return (
    <>
      <ToList onList={onList} />
      <header className="defs-hero" style={tint(look.hue)} onPointerMove={follow}>
        {kind === "agent" ? <Someone look={look} /> : <Plate look={look} size={104} />}
        {skills.length > 0 ? (
          <div className="defs-lent">
            {skills.slice(0, shownSkills).map((skill) => (
              <Skill key={skill.name} name={skill.name} onOpen={onOpen} />
            ))}
            {skills.length > shownSkills ? (
              <button
                type="button"
                className="defs-rest"
                aria-label="All its skills"
                disabled={!onSkills}
                onClick={onSkills}
              >
                +{skills.length - shownSkills}
              </button>
            ) : null}
          </div>
        ) : null}
        <div className="defs-hero-pane">
          <div>
            <h1 id={settingsHeadingId}>{titleOf(name)}</h1>
            <p>{description}</p>
          </div>
          <div className="defs-acts">{children}</div>
        </div>
      </header>
    </>
  )
}

import type { DefinitionRuns, DefinitionSkill } from "../model/definition"
import { agentForProvider } from "../../../model/composer-options"
import { CatalogueModelPicker } from "../../../ui/catalogue-model-picker"
import { DesktopIcon } from "../../../ui/icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuCheckboxItem,
} from "../../../ui/menu"
import { runningWith } from "../application/changes"
import {
  hasSkill,
  noRuns,
  sameRef,
  titleOf,
  withSkill,
  type Ref,
  type Saved,
} from "../model/definition"
import { lookOf } from "../model/look"
import { Face } from "./art"
import { useSaved } from "./definitions-context"
import { modelOf, useModels, withTheirs } from "./use-models"

export function useGiveSkill(): (agent: Saved, skill: string) => void {
  const { saveAndUse } = useSaved()
  return (agent, skill) => {
    const runs = agent.runs ?? noRuns
    const note = `${titleOf(skill)} ${hasSkill(runs, skill) ? "removed" : "added"}`
    void saveAndUse(
      `${titleOf(agent.name)} could not be changed`,
      agent,
      runningWith(agent, withSkill(runs, skill), note),
      "runs",
    )
  }
}

export function RunsOnChoice({
  item,
  seen,
  runs,
}: {
  item: Saved
  seen: number
  runs: DefinitionRuns | undefined
}) {
  const { saveAndUse, busy } = useSaved()
  const models = useModels()
  const shown = withTheirs(runs, models)
  const model = modelOf(runs, shown)
  const canChange = seen === item.inUse && !item.archived
  if (!canChange && !runs?.model) return null
  return (
    <div data-runs-on>
      <h3>Runs on</h3>
      {model || canChange ? (
        <CatalogueModelPicker
          className="defs-model"
          models={shown}
          value={model ?? null}
          level={runs?.effort ?? null}
          disabled={!canChange || busy}
          onChange={(next, effort) => {
            const listed = models.find(
              ({ provider, modelId }) =>
                provider === next.provider && modelId === next.modelId,
            )
            const agent = agentForProvider(next.provider)
            if (!listed || !agent) return
            void saveAndUse(
              `${titleOf(item.name)} could not be changed`,
              item,
              runningWith(
                item,
                {
                  agent,
                  model: next.modelId,
                  ...(effort === undefined ? {} : { effort }),
                  skills: runs?.skills ?? [],
                },
                `Runs on ${listed.displayName}`,
              ),
              "runs",
            )
          }}
        />
      ) : null}
    </div>
  )
}

const skillsShown = 5

function SkillLink({ name, onOpen }: { name: string; onOpen: (ref: Ref) => void }) {
  const { all } = useSaved()
  const ref: Ref = { kind: "skill", name }
  const saved = all.find((each) => sameRef(each, ref))
  return (
    <button
      type="button"
      className="defs-link"
      disabled={!saved}
      onClick={() => onOpen(ref)}
    >
      <Face kind="skill" look={lookOf(ref, saved?.look)} size={22} />
      <span>{titleOf(name)}</span>
    </button>
  )
}

export function SkillsShort({
  skills,
  onOpen,
  onAdd,
}: {
  skills: readonly DefinitionSkill[]
  onOpen: (ref: Ref) => void
  onAdd: (() => void) | undefined
}) {
  if (skills.length === 0 && !onAdd) return null
  const shown = onAdd ? skills.slice(0, skillsShown) : skills
  return (
    <div>
      <h3>Skills</h3>
      {shown.map(({ name }) => (
        <SkillLink key={name} name={name} onOpen={onOpen} />
      ))}
      {skills.length > shown.length ? (
        <button type="button" className="defs-link" onClick={onAdd}>
          All {skills.length}
        </button>
      ) : null}
      {onAdd ? (
        <button type="button" className="defs-link defs-add" onClick={onAdd}>
          <DesktopIcon name="add" size={14} />
          Add
        </button>
      ) : null}
    </div>
  )
}

export function AgentsWithSkill({
  skill,
  onOpen,
}: {
  skill: Saved
  onOpen: (ref: Ref) => void
}) {
  const { all, busy } = useSaved()
  const give = useGiveSkill()
  const agents = all.filter((each) => each.kind === "agent" && !each.archived)
  if (agents.length === 0) return null
  return (
    <div>
      <h3>Agents</h3>
      {agents
        .filter((agent) => hasSkill(agent.runs, skill.name))
        .map((agent) => (
          <button
            key={agent.name}
            type="button"
            className="defs-link"
            onClick={() => onOpen(agent)}
          >
            <Face kind="agent" look={lookOf(agent, agent.look)} size={22} />
            <span>{titleOf(agent.name)}</span>
          </button>
        ))}
      <DropdownMenu modal={false}>
        <DropdownMenuTrigger asChild>
          <button type="button" className="defs-link defs-add">
            <DesktopIcon name="add" size={14} />
            Give to an agent
          </button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="start" className="defs-long-menu">
          {agents.map((agent) => (
            <MenuCheckboxItem
              key={agent.name}
              checked={hasSkill(agent.runs, skill.name)}
              disabled={busy}
              onSelect={(event: Event) => event.preventDefault()}
              onCheckedChange={() => give(agent, skill.name)}
            >
              {titleOf(agent.name)}
            </MenuCheckboxItem>
          ))}
        </DropdownMenuContent>
      </DropdownMenu>
    </div>
  )
}

import { useState } from "react"
import type { DefinitionKind } from "../model/definition"
import { Button } from "@nessa-ui/react/button"
import { SearchField } from "@nessa-ui/react/search-field"
import {
  SegmentedControl,
  SegmentedControlOption,
} from "@nessa-ui/react/segmented-control"
import { AgentMark } from "../../../../onboarding/ui/agent-mark"
import { DesktopIcon } from "../../../ui/icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuCheckboxItem,
  MenuItem,
  MenuRadioGroup,
  MenuRadioItem,
  MenuSeparator,
  MenuShortcut,
} from "../../../ui/menu"
import { SettingsHeaderAction } from "../../ui/settings-controls"
import { titleOf, type Ref, type Saved } from "../model/definition"
import type { OnComputer } from "../model/found"
import {
  listed,
  partOf,
  type Asked,
  type Part,
  type Show,
  type Sort,
} from "../model/listing"
import { lookOf, type Look } from "../model/look"
import { Face, follow, Plate, Someone, tint } from "./art"
import { useSaved } from "./definitions-context"
import { ReadFailure } from "../../../teams/ui/read-failure"
import { FoundDialog, FoundStrip } from "./found-dialog"
import { ItemMenu } from "./item-menu"
import { MakeDialog } from "./look-dialog"
import { useModelName } from "./use-models"

const sorts: Readonly<Record<Sort, string>> = {
  changed: "Last changed",
  used: "Most used",
  name: "Name",
}
const shows: readonly (readonly [Show, string])[] = [
  ["all", "All"],
  ["agent", "Agents"],
  ["skill", "Skills"],
]
const partNames: Readonly<Record<DefinitionKind, string>> = {
  agent: "Agents",
  skill: "Skills",
}

interface Opens {
  readonly onOpen: (item: Saved, tab?: "versions") => void
}

function RunsOn({ item }: { item: Saved }) {
  const name = useModelName(item.runs)
  if (!name) return null
  return (
    <span className="defs-line">
      {item.runs?.agent ? <AgentMark id={item.runs.agent} name="" /> : null}
      {name}
    </span>
  )
}

function Card({ item, onOpen }: Opens & { item: Saved }) {
  const look = lookOf(item, item.look)
  return (
    <li
      className={`defs-card defs-${item.kind}`}
      style={tint(look.hue)}
      data-away={item.archived || undefined}
      data-definition={`${item.kind}/${item.name}`}
    >
      {item.kind === "agent" ? <Someone look={look} /> : <Plate look={look} size={76} />}
      {item.latest > item.inUse ? <span className="defs-news">New version</span> : null}
      <div className="defs-pane">
        <button type="button" className="defs-open" onClick={() => onOpen(item)}>
          {titleOf(item.name)}
        </button>
        <p>{item.description}</p>
        <div className="defs-foot">
          <RunsOn item={item} />
          <span>Version {item.inUse}</span>
        </div>
      </div>
      <ItemMenu item={item} onVersions={() => onOpen(item, "versions")} />
    </li>
  )
}

function Row({ item, onOpen }: Opens & { item: Saved }) {
  const look = lookOf(item, item.look)
  return (
    <li
      className="defs-row"
      style={tint(look.hue)}
      data-away={item.archived || undefined}
      data-definition={`${item.kind}/${item.name}`}
    >
      <Face kind={item.kind} look={look} size={34} />
      <span className="defs-words">
        <button type="button" className="defs-open" onClick={() => onOpen(item)}>
          {titleOf(item.name)}
        </button>
        <small>{item.description}</small>
      </span>
      <RunsOn item={item} />
      <ItemMenu item={item} onVersions={() => onOpen(item, "versions")} />
    </li>
  )
}

function PartOfList({
  part,
  onOpen,
  onNew,
  onAll,
}: Opens & { part: Part; onNew: (() => void) | undefined; onAll: () => void }) {
  const { kind, items, count, looks } = part
  return (
    <section className="defs-part" aria-label={partNames[kind]}>
      <header>
        <h2>{partNames[kind]}</h2>
        <span>{count}</span>
      </header>
      {looks === "rows" ? (
        <ul role="list" className="defs-rows">
          {items.map((item) => (
            <Row key={item.name} item={item} onOpen={onOpen} />
          ))}
        </ul>
      ) : (
        <ul role="list" className="defs-cards">
          {items.map((item) => (
            <Card key={item.name} item={item} onOpen={onOpen} />
          ))}
          {onNew && items.length === count ? (
            <li>
              <button type="button" className="defs-new" data-kind={kind} onClick={onNew}>
                <DesktopIcon name="add" size={20} />
                {kind === "agent" ? "New agent" : "New skill"}
              </button>
            </li>
          ) : null}
        </ul>
      )}
      {items.length < count ? (
        <Button variant="ghost" size="28" className="defs-all" onClick={onAll}>
          Show all {count}
        </Button>
      ) : null}
    </section>
  )
}

function Filter({
  asked,
  onAsk,
  away,
}: {
  asked: Asked
  onAsk: (asked: Asked) => void
  away: number
}) {
  return (
    <DropdownMenu modal={false}>
      <DropdownMenuTrigger asChild>
        <button
          type="button"
          className="defs-filter"
          data-chosen={asked.putAway || undefined}
        >
          {asked.putAway ? "Put away" : sorts[asked.sort]}
          <DesktopIcon name="chevronDown" size={12} />
        </button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end">
        <MenuRadioGroup
          value={asked.sort}
          onValueChange={(sort) => onAsk({ ...asked, sort: sort as Sort })}
        >
          {(Object.keys(sorts) as Sort[]).map((sort) => (
            <MenuRadioItem key={sort} value={sort}>
              {sorts[sort]}
            </MenuRadioItem>
          ))}
        </MenuRadioGroup>
        <MenuSeparator />
        <MenuCheckboxItem
          checked={asked.putAway}
          onCheckedChange={(putAway) => onAsk({ ...asked, putAway: putAway === true })}
        >
          Put away
          <MenuShortcut>{away}</MenuShortcut>
        </MenuCheckboxItem>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

export function DefinitionsList({
  asked,
  onAsk,
  onComputer,
  unread,
  onLookAgain,
  onOpen,
  onMake,
}: Opens & {
  asked: Asked
  onAsk: (asked: Asked) => void
  onComputer: OnComputer | undefined
  unread: boolean
  onLookAgain: () => Promise<void>
  onMake: (ref: Ref, look: Look) => void
}) {
  const { all } = useSaved()
  const [making, setMaking] = useState<DefinitionKind>()
  const [isLooking, setLooking] = useState(false)
  const rows = listed(all, asked)
  const isPlain = !asked.putAway && asked.words.trim() === ""
  return (
    <div className="defs-list" onPointerMove={follow}>
      <SettingsHeaderAction>
        <DropdownMenu modal={false}>
          <DropdownMenuTrigger asChild>
            <Button size="sm">
              <DesktopIcon name="add" size={16} />
              New
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end">
            <MenuItem onSelect={() => setMaking("agent")}>New agent…</MenuItem>
            <MenuItem onSelect={() => setMaking("skill")}>New skill…</MenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      </SettingsHeaderAction>
      {all.length > 0 ? (
        <div className="defs-tools">
          <SearchField
            aria-label="Search agents and skills"
            placeholder="Search"
            value={asked.words}
            onValueChange={(words) => onAsk({ ...asked, words })}
          />
          <Filter
            asked={asked}
            onAsk={onAsk}
            away={all.filter((item) => item.archived).length}
          />
          <SegmentedControl
            mode="radio"
            aria-label="Show"
            value={asked.show}
            onValueChange={(show) => onAsk({ ...asked, show: show as Show })}
          >
            {shows.map(([show, label]) => (
              <SegmentedControlOption key={show} value={show}>
                {label}
              </SegmentedControlOption>
            ))}
          </SegmentedControl>
        </div>
      ) : null}
      {isPlain && unread ? (
        <ReadFailure
          flush
          text="This computer’s agents and skills could not be read."
          retry={() => void onLookAgain()}
        />
      ) : null}
      {isPlain && onComputer ? (
        <FoundStrip found={onComputer} onOpen={() => setLooking(true)} />
      ) : null}
      {(["agent", "skill"] as const).map((kind) => {
        const part = partOf(rows, kind, asked)
        return part ? (
          <PartOfList
            key={kind}
            part={part}
            onOpen={onOpen}
            onNew={isPlain ? () => setMaking(kind) : undefined}
            onAll={() => onAsk({ ...asked, show: kind })}
          />
        ) : null
      })}
      {all.length === 0 ? (
        <div className="defs-cards defs-start">
          {(["agent", "skill"] as const).map((kind) => (
            <button
              key={kind}
              type="button"
              className="defs-new"
              data-kind={kind}
              onClick={() => setMaking(kind)}
            >
              <DesktopIcon name="add" size={20} />
              {kind === "agent" ? "New agent" : "New skill"}
            </button>
          ))}
        </div>
      ) : rows.length === 0 ? (
        <p className="defs-empty">
          {asked.putAway && asked.words.trim() === ""
            ? "Nothing is put away."
            : "Nothing matches."}
        </p>
      ) : null}
      {making ? (
        <MakeDialog kind={making} onClose={() => setMaking(undefined)} onMake={onMake} />
      ) : null}
      {isLooking && onComputer ? (
        <FoundDialog
          found={onComputer}
          onLookAgain={onLookAgain}
          onClose={() => setLooking(false)}
        />
      ) : null}
    </div>
  )
}

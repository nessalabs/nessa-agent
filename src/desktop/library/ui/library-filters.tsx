import type { ReactNode } from "react"
import {
  SegmentedControl,
  SegmentedControlOption,
} from "@nessa-ui/react/segmented-control"
import { openSettings } from "../../settings"
import { DesktopIcon, type DesktopIconRole } from "../../ui/icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
  MenuRadioGroup,
  MenuRadioItem,
  MenuSeparator,
} from "../../ui/menu"
import {
  appChoiceName,
  appOfChoice,
  appOffers,
  anyApp,
  fromChoices,
  fromNames,
  typeNames,
  typeOffers,
  type LibraryFrom,
  type LibraryQuestion,
  type LibraryType,
} from "../model/library-ask"
import { rowsDrawn, type LibraryFeed } from "../model/library-feed"
import type { LibraryWhere } from "../model/library-place"
import { whereChoices, whereNames } from "../model/library-where"
import { typeIcons } from "./kind-icons"
import type { LibraryShelf } from "./use-library-shelf"

export type LibraryLayout = "grid" | "list"

export function LibraryFilters({
  question,
  onQuestion,
  feed,
  layout,
  onLayout,
  shelf,
}: {
  question: LibraryQuestion
  onQuestion: (question: LibraryQuestion) => void
  feed: LibraryFeed
  layout: LibraryLayout
  onLayout: (layout: LibraryLayout) => void
  shelf: LibraryShelf
}) {
  const apps = appOffers(feed.apps, rowsDrawn(feed), question.app)
  return (
    <div className="library-filters">
      <FilterMenu
        label={typeNames[question.type]}
        name="Type"
        value={question.type}
        choices={typeOffers(feed.kinds, question.type)}
        nameOf={(type) => typeNames[type]}
        icons={typeIcons}
        onChoose={(type: LibraryType) => onQuestion({ ...question, type })}
      />
      {apps.length > 0 ? (
        <FilterMenu
          label={appChoiceName(question.app ?? anyApp)}
          name="App"
          value={question.app ?? anyApp}
          choices={apps}
          nameOf={appChoiceName}
          onChoose={(choice: string) =>
            onQuestion({ ...question, app: appOfChoice(choice) })
          }
        />
      ) : null}
      <FilterMenu
        label={fromNames[question.from]}
        name="From"
        value={question.from}
        choices={fromChoices}
        nameOf={(from) => fromNames[from]}
        onChoose={(from: LibraryFrom) => onQuestion({ ...question, from })}
      />
      {shelf.places.offered || shelf.place.where !== "any" ? (
        <WhereMenu shelf={shelf} />
      ) : null}
      <SegmentedControl
        mode="radio"
        aria-label="Show artifacts as"
        className="library-layout"
        value={layout}
        onValueChange={(value) => onLayout(value === "list" ? "list" : "grid")}
      >
        <SegmentedControlOption value="grid" aria-label="Grid">
          <GridGlyph />
        </SegmentedControlOption>
        <SegmentedControlOption value="list" aria-label="List">
          <ListGlyph />
        </SegmentedControlOption>
      </SegmentedControl>
    </div>
  )
}

function WhereMenu({ shelf: { place, go, places } }: { shelf: LibraryShelf }) {
  const { syncing } = places
  return (
    <FilterMenu
      label={whereNames[place.where]}
      name="Where"
      value={place.where}
      choices={whereChoices(places.known, place.where)}
      nameOf={(where) => whereNames[where]}
      onChoose={(where: LibraryWhere) => go({ type: "where", where })}
    >
      {syncing === undefined ? null : (
        <>
          <MenuSeparator />
          <MenuItem onSelect={() => openSettings("accounts")}>
            {syncing ? "Turn off syncing…" : "Turn on syncing…"}
          </MenuItem>
        </>
      )}
    </FilterMenu>
  )
}

function FilterMenu<T extends string>({
  label,
  name,
  value,
  choices,
  nameOf,
  icons,
  onChoose,
  children,
}: {
  label: string
  name: string
  value: T
  choices: readonly T[]
  nameOf: (choice: T) => string
  icons?: Readonly<Record<T, DesktopIconRole>>
  onChoose: (value: T) => void
  children?: ReactNode
}) {
  return (
    <DropdownMenu modal={false}>
      <DropdownMenuTrigger asChild>
        <button
          type="button"
          className="library-filter"
          aria-label={`${name}: ${label}`}
          data-library-filter={name.toLowerCase()}
        >
          <span>{label}</span>
          <DesktopIcon name="chevronDown" size={12} />
        </button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="library-filter-menu">
        <MenuRadioGroup
          value={value}
          onValueChange={(next) => {
            const picked = choices.find((choice) => choice === next)
            if (picked !== undefined) onChoose(picked)
          }}
        >
          {choices.map((choice) => (
            <MenuRadioItem key={choice} value={choice}>
              {icons ? <DesktopIcon name={icons[choice]} /> : null}
              {nameOf(choice)}
            </MenuRadioItem>
          ))}
        </MenuRadioGroup>
        {children}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

function GridGlyph() {
  return (
    <svg
      width="14"
      height="14"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.8"
      aria-hidden="true"
    >
      <rect x="4" y="4" width="7" height="7" rx="1.5" />
      <rect x="13" y="4" width="7" height="7" rx="1.5" />
      <rect x="4" y="13" width="7" height="7" rx="1.5" />
      <rect x="13" y="13" width="7" height="7" rx="1.5" />
    </svg>
  )
}

function ListGlyph() {
  return (
    <svg
      width="14"
      height="14"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      aria-hidden="true"
    >
      <path d="M9 6h11M9 12h11M9 18h11M4 6h1M4 12h1M4 18h1" />
    </svg>
  )
}

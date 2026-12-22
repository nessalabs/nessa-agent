import { useEffect, useRef, type ReactNode } from "react"
import { DropdownMenuItem, DropdownMenuSeparator } from "@nessa-ui/react/dropdown-menu"
import {
  SegmentedControl,
  SegmentedControlOption,
} from "@nessa-ui/react/segmented-control"
import { useNow } from "../../../clock"
import { Movable, MoveItems, useArranged } from "../../pages-mock/library-folders"
import { CloudItems, CloudNote, WhereFilter } from "../../pages-mock/cloud-status"
import { pagesMockOn } from "../../pages-mock/flag"
import { useMock } from "../../pages-mock/model"
import { useCardLocked, useCopyMeta } from "../../pages-mock/window-parts"
import { DesktopIcon, type DesktopIconRole } from "../../ui/icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuRadioGroup,
  MenuRadioItem,
} from "../../ui/menu"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { selectChannels, selectGateways } from "../../workspace/adapters/store/selectors"
import { pageNames } from "../../workspace/model/sidebar-view"
import { artifactTitleOf } from "../../workspace/model/artifacts"
import { useOutputsMenu } from "../../workspace/ui/chat-views/outputs-menu"
import {
  appChoiceName,
  appOfChoice,
  appOffers,
  anyApp,
  fromChoices,
  fromNames,
  kindNames,
  projectOf,
  typeNames,
  typeOffers,
  type LibraryFrom,
  type LibraryQuestion,
  type LibraryType,
} from "../model/library-ask"
import {
  hasMore,
  reading,
  refusedGateways,
  rowsDrawn,
  stillAdding,
  type LibraryFeed,
} from "../model/library-feed"
import { fileOf, rowKey, sessionOf, whenOf, type LibraryRow } from "../model/library-row"
import type { LibraryKind } from "../../workspace/model/artifact-library"

export type LibraryLayout = "grid" | "list"

export interface RowActions {
  readonly open: (row: LibraryRow) => void
  readonly goToChat: (row: LibraryRow) => void
  readonly deleted: () => void
}

export function LibraryFilters({
  question,
  onQuestion,
  feed,
  layout,
  onLayout,
}: {
  question: LibraryQuestion
  onQuestion: (question: LibraryQuestion) => void
  feed: LibraryFeed
  layout: LibraryLayout
  onLayout: (layout: LibraryLayout) => void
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
      <WhereFilter />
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

function FilterMenu<T extends string>({
  label,
  name,
  value,
  choices,
  nameOf,
  icons,
  onChoose,
}: {
  label: string
  name: string
  value: T
  choices: readonly T[]
  nameOf: (choice: T) => string
  icons?: Readonly<Record<T, DesktopIconRole>>
  onChoose: (value: T) => void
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
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

export function LibraryResults({
  question,
  feed,
  layout,
  scoped,
  actions,
  onMore,
  flat = false,
}: {
  flat?: boolean
  question: LibraryQuestion
  feed: LibraryFeed
  layout: LibraryLayout
  scoped: boolean
  actions: RowActions
  onMore: () => void
}) {
  const rows = useArranged(rowsDrawn(feed), flat)
  const now = useNow(60_000)
  const channels = useWorkspaceSelector(selectChannels)
  const whereOf = (row: LibraryRow) =>
    scoped
      ? ""
      : (projectOf(row, channels)?.name ??
        (row.reach === "share" ? pageNames.shared : ""))
  const metaOf = (row: LibraryRow) => {
    const when = whenOf(row, question.sort, now)
    const where = whereOf(row)
    return where ? `${where} · ${when}` : when
  }
  const loading = reading(feed)
  const placed = useMock((state) => state.where !== "any")
  return (
    <>
      {rows.length === 0 && !loading && !hasMore(feed) ? (
        <p className="library-empty">
          {placed ||
          question.query !== "" ||
          question.type !== "any" ||
          question.from !== "anyone" ||
          question.app !== null
            ? "Nothing matches."
            : "Nothing published yet."}
        </p>
      ) : null}
      {layout === "grid" ? (
        <ul role="list" className="library-grid" data-library-results="grid">
          {rows.map((row) => (
            <li key={rowKey(row)}>
              <Movable id={row.artifactId} onOpen={() => actions.open(row)}>
                <ArtifactCard row={row} meta={metaOf(row)} actions={actions} />
              </Movable>
            </li>
          ))}
        </ul>
      ) : (
        <ul role="list" className="library-list" data-library-results="list">
          {rows.map((row) => (
            <li key={rowKey(row)}>
              <Movable id={row.artifactId} onOpen={() => actions.open(row)}>
                <ArtifactListRow
                  row={row}
                  project={whereOf(row)}
                  when={whenOf(row, question.sort, now)}
                  actions={actions}
                />
              </Movable>
            </li>
          ))}
        </ul>
      )}
      <FeedFoot feed={feed} onMore={onMore} />
    </>
  )
}

function FeedFoot({ feed, onMore }: { feed: LibraryFeed; onMore: () => void }) {
  const sentinel = useRef<HTMLDivElement>(null)
  const more = hasMore(feed)
  const gateways = useWorkspaceSelector(selectGateways)
  useEffect(() => {
    const node = sentinel.current
    if (!node || !more) return
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((entry) => entry.isIntersecting)) onMore()
      },
      { rootMargin: "400px" },
    )
    observer.observe(node)
    return () => observer.disconnect()
  }, [more, onMore, feed.shown.length])
  const refused = refusedGateways(feed)
  const label = (gatewayId: string) =>
    gateways.find((gateway) => gateway.gatewayId === gatewayId)?.label ?? gatewayId
  return (
    <div className="library-foot">
      {more ? (
        <div ref={sentinel} className="library-sentinel" aria-hidden="true" />
      ) : null}
      {stillAdding(feed) ? (
        <p className="library-note">Some chats are still being added.</p>
      ) : null}
      {refused.map((gateway) => (
        <p key={gateway.gatewayId} className="library-note" data-library-refused>
          {gateway.refused === "unavailable"
            ? `${label(gateway.gatewayId)} has no Library.`
            : `Couldn’t read ${label(gateway.gatewayId)}’s Library.`}
        </p>
      ))}
    </div>
  )
}

function ArtifactCard({
  row,
  meta,
  actions,
}: {
  row: LibraryRow
  meta: string
  actions: RowActions
}) {
  const title = artifactTitleOf(row.name)
  const copied = useCopyMeta(row.artifactId)
  const locked = useCardLocked(row.artifactId)
  return (
    <div
      className="library-card"
      data-locked={locked || undefined}
      data-library-card={row.name}
    >
      <button
        type="button"
        className="library-card-open"
        disabled={locked}
        onClick={() => actions.open(row)}
        aria-label={`Open ${title}`}
      >
        <span className="library-thumb" data-kind={thumbOf(row.kind)}>
          <Thumb kind={row.kind} title={title} />
        </span>
        <span className="library-card-text">
          <span className="library-card-title">{title}</span>
          <span className="library-card-meta">
            {copied ?? (
              <>
                <CloudNote id={row.artifactId} />
                {meta}
              </>
            )}
          </span>
        </span>
      </button>
      <RowMenu row={row} actions={actions} className="library-card-more" />
    </div>
  )
}

function ArtifactListRow({
  row,
  project,
  when,
  actions,
}: {
  row: LibraryRow
  project: string
  when: string
  actions: RowActions
}) {
  const title = artifactTitleOf(row.name)
  return (
    <div className="library-row" data-library-row={row.name}>
      <button
        type="button"
        className="library-row-open"
        onClick={() => actions.open(row)}
      >
        <span className="library-row-icon">
          <KindIcon kind={row.kind} />
        </span>
        <span className="library-row-text">
          <span className="library-row-title">{title}</span>
          <span className="library-row-chat">
            <CloudNote id={row.artifactId} />
            {row.chatTitle ?? kindNames[row.kind]}
          </span>
        </span>
        <span className="library-row-project">{project}</span>
        <span className="library-row-when">{when}</span>
      </button>
      <RowMenu row={row} actions={actions} className="library-row-more" />
    </div>
  )
}

function RowMenu({
  row,
  actions,
  className,
}: {
  row: LibraryRow
  actions: RowActions
  className: string
}) {
  const sessionId = sessionOf(row)
  const { menu, dialogs } = useOutputsMenu({
    sessionId,
    file: fileOf(row),
    refresh: false,
    onDeleted: actions.deleted,
  })
  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <button
            type="button"
            className={className}
            aria-label={`More for ${artifactTitleOf(row.name)}`}
          >
            <DesktopIcon name="moreHorizontal" size={15} />
          </button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" className="library-row-menu">
          <DropdownMenuItem data-library-action="open" onSelect={() => actions.open(row)}>
            <DesktopIcon name="open" size={16} aria-hidden="true" />
            <span>Open</span>
          </DropdownMenuItem>
          <DropdownMenuItem
            data-library-action="chat"
            onSelect={() => actions.goToChat(row)}
          >
            <DesktopIcon name="newSession" size={16} aria-hidden="true" />
            <span>Go to chat</span>
          </DropdownMenuItem>
          <CloudItems id={row.artifactId} />
          <MoveItems id={row.artifactId} />
          {menu ? <DropdownMenuSeparator /> : null}
          {menu}
        </DropdownMenuContent>
      </DropdownMenu>
      {dialogs}
    </>
  )
}

type ThumbKind = "doc" | "page" | "sheet" | "file"

const thumbs: Readonly<Record<LibraryKind, ThumbKind>> = {
  document: "doc",
  text: "doc",
  word: "doc",
  pdf: "doc",
  page: "page",
  dashboard: "sheet",
  spreadsheet: "sheet",
  data: "sheet",
  slides: "page",
  image: "file",
  video: "file",
  audio: "file",
  code: "doc",
  archive: "file",
  other: "file",
}

function thumbOf(kind: LibraryKind): ThumbKind {
  return thumbs[kind]
}

export function Thumb({ kind, title }: { kind: LibraryKind; title: string }): ReactNode {
  switch (thumbOf(kind)) {
    case "doc":
      return (
        <span className="library-thumb-sheet" aria-hidden="true">
          <span className="library-thumb-title">{title}</span>
          <span className="library-thumb-line" data-w="94" />
          <span className="library-thumb-line" data-w="88" />
          <span className="library-thumb-line" data-w="91" />
          <span className="library-thumb-line" data-w="52" />
          <span className="library-thumb-line" data-w="40" data-head="" />
          <span className="library-thumb-line" data-w="90" />
          <span className="library-thumb-line" data-w="84" />
        </span>
      )
    case "page":
      return (
        <span className="library-thumb-sheet library-thumb-browser" aria-hidden="true">
          <span className="library-thumb-bar">
            <span />
            <span />
            <span />
          </span>
          <span className="library-thumb-hero">
            <span className="library-thumb-dot" />
            <span className="library-thumb-line" data-w="70" data-head="" />
            <span className="library-thumb-field" />
            <span className="library-thumb-button" />
          </span>
        </span>
      )
    case "sheet":
      return (
        <span className="library-thumb-sheet library-thumb-grid" aria-hidden="true">
          {Array.from({ length: 18 }, (_, index) => (
            <span key={index} />
          ))}
        </span>
      )
    case "file":
      return (
        <span className="library-thumb-icon" aria-hidden="true">
          <KindIcon kind={kind} size={22} />
        </span>
      )
  }
}

const kindIcons: Readonly<Record<LibraryKind, DesktopIconRole>> = {
  document: "file",
  page: pagesMockOn ? "codeKind" : "site",
  dashboard: "dashboardKind",
  text: "textKind",
  word: "wordKind",
  spreadsheet: "spreadsheetKind",
  slides: "slidesKind",
  pdf: "pdfKind",
  image: "picture",
  video: "videoKind",
  audio: "audioKind",
  code: "codeKind",
  data: "dataKind",
  archive: "archiveKind",
  other: "otherKind",
}

const typeIcons: Readonly<Record<LibraryType, DesktopIconRole>> = {
  any: "library",
  ...kindIcons,
}

function KindIcon({ kind, size = 15 }: { kind: LibraryKind; size?: number }) {
  return <DesktopIcon name={kindIcons[kind]} size={size} aria-hidden="true" />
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

import { EmptyArt } from "@nessa-ui/react/empty-art"
import { EmptyState } from "@nessa-ui/react/empty-state"
import { useEffect, useMemo, useRef, type ReactNode } from "react"
import { useNow } from "../../../clock"
import { FileGlyph } from "../../ui/file-glyph/file-glyph"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { selectChannels, selectGateways } from "../../workspace/adapters/store/selectors"
import type { LibraryKind } from "../../workspace/model/artifact-library"
import { artifactTitleOf } from "../../workspace/model/artifacts"
import { pageNames } from "../../workspace/model/sidebar-view"
import { kindNames, projectOf, type LibraryQuestion } from "../model/library-ask"
import {
  hasMore,
  reading,
  refusedGateways,
  stillAdding,
  type LibraryFeed,
} from "../model/library-feed"
import { rowKey, whenOf, type LibraryRow } from "../model/library-row"
import { whereNote } from "../model/library-where"
import type { LibraryLayout } from "./library-filters"
import { RowShell, type RowActions } from "./library-row-menu"
import { RenameArtifact } from "./rename-artifact"
import { focusBeside, useFocusKept } from "./use-focus-kept"
import type { LibraryShelf } from "./use-library-shelf"

export function LibraryResults({
  question,
  feed,
  layout,
  scoped,
  actions,
  shelf,
  onMore,
  onAgain,
}: {
  question: LibraryQuestion
  feed: LibraryFeed
  layout: LibraryLayout
  scoped: boolean
  actions: RowActions
  shelf: LibraryShelf
  onMore: () => void
  onAgain: () => void
}) {
  const { rows, places, place } = shelf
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
  const noteOf = (row: LibraryRow) => {
    const note = whereNote(row, places.known, place.where)
    return note === undefined ? "" : `${note} · `
  }
  const focus = useFocusKept(useMemo(() => rows.map(rowKey), [rows]))
  const loading = reading(feed)
  const { naming } = shelf.place
  const unread = places.unread && (place.where !== "any" || places.busy)
  return (
    <>
      {rows.length === 0 &&
      shelf.tiles.length === 0 &&
      !loading &&
      !hasMore(feed) &&
      !shelf.whereUnknown ? (
        !shelf.narrowed && place.folder === null ? (
          <EmptyState media={<EmptyArt scene="files" />} title="Nothing here yet" />
        ) : (
          <p className="library-empty">
            {shelf.narrowed ? "Nothing matches." : "This folder is empty."}
          </p>
        )
      ) : null}
      {unread ? (
        <p className="library-note library-unread">
          Couldn’t read where your artifacts are.{" "}
          <button type="button" className="library-again" onClick={places.retry}>
            Try again
          </button>
        </p>
      ) : null}
      {layout === "grid" ? (
        <ul role="list" className="library-grid" data-library-results="grid" {...focus}>
          {rows.map((row) => (
            <li key={rowKey(row)}>
              <ArtifactCard
                row={row}
                meta={`${noteOf(row)}${metaOf(row)}`}
                actions={actions}
                shelf={shelf}
              />
            </li>
          ))}
        </ul>
      ) : (
        <ul role="list" className="library-list" data-library-results="list" {...focus}>
          {rows.map((row) => (
            <li key={rowKey(row)}>
              <ArtifactListRow
                row={row}
                note={noteOf(row)}
                project={whereOf(row)}
                when={whenOf(row, question.sort, now)}
                actions={actions}
                shelf={shelf}
              />
            </li>
          ))}
        </ul>
      )}
      <FeedFoot
        feed={feed}
        waiting={shelf.whereUnknown}
        onMore={onMore}
        onAgain={onAgain}
      />
      {naming?.kind === "artifact" ? (
        <RenameArtifact
          name={naming.from}
          {...(naming.title === undefined ? {} : { title: naming.title })}
          onClose={() => shelf.go({ type: "named" })}
          onReturnFocus={() => focusBeside(focus.ref.current?.closest(".library-page"))}
          onRename={(name) =>
            shelf.folders.renameArtifact(naming.artifact, naming.from, name)
          }
        />
      ) : null}
    </>
  )
}

export function FeedFoot({
  feed,
  waiting,
  onMore,
  onAgain,
}: {
  feed: LibraryFeed
  waiting: boolean
  onMore: () => void
  onAgain: () => void
}) {
  const sentinel = useRef<HTMLDivElement>(null)
  const more = hasMore(feed)
  const gateways = useWorkspaceSelector(selectGateways)
  useEffect(() => {
    const node = sentinel.current
    if (!node || !more || waiting) return
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((entry) => entry.isIntersecting)) onMore()
      },
      { rootMargin: "400px" },
    )
    observer.observe(node)
    return () => observer.disconnect()
  }, [more, waiting, onMore, feed.shown.length])
  const refused = refusedGateways(feed)
  const label = (gatewayId: string) =>
    gateways.find((gateway) => gateway.gatewayId === gatewayId)?.label ?? gatewayId
  return (
    <div className="library-foot">
      {more ? (
        <div ref={sentinel} className="library-sentinel" aria-hidden="true" />
      ) : null}
      {stillAdding(feed) ? (
        <p className="library-note">Some chats could not be checked.</p>
      ) : null}
      {refused.map((gateway) => (
        <p key={gateway.gatewayId} className="library-note" data-library-refused>
          {gateway.refused === "unavailable"
            ? `${label(gateway.gatewayId)} has no Library.`
            : `Couldn’t read ${label(gateway.gatewayId)}’s Library.`}{" "}
          {gateway.refused === "unavailable" ? null : (
            <button type="button" className="library-again" onClick={onAgain}>
              Try again
            </button>
          )}
        </p>
      ))}
    </div>
  )
}

function ArtifactCard({
  row,
  meta,
  actions,
  shelf,
}: {
  row: LibraryRow
  meta: string
  actions: RowActions
  shelf: LibraryShelf
}) {
  const title = artifactTitleOf(row)
  return (
    <RowShell
      row={row}
      actions={actions}
      shelf={shelf}
      className="library-card"
      data-library-card={row.name}
      moreClassName="library-card-more"
    >
      <button
        type="button"
        className="library-card-open"
        disabled={!actions.opens(row)}
        onClick={() => actions.open(row)}
        aria-label={`Open ${title}`}
      >
        <span className="library-thumb" data-kind={thumbOf(row.kind)}>
          <Thumb kind={row.kind} title={title} />
        </span>
        <span className="library-card-text">
          <span className="library-card-title">{title}</span>
          <span className="library-card-meta">{meta}</span>
        </span>
      </button>
    </RowShell>
  )
}

function ArtifactListRow({
  row,
  note,
  project,
  when,
  actions,
  shelf,
}: {
  row: LibraryRow
  note: string
  project: string
  when: string
  actions: RowActions
  shelf: LibraryShelf
}) {
  const title = artifactTitleOf(row)
  return (
    <RowShell
      row={row}
      actions={actions}
      shelf={shelf}
      className="library-row"
      data-library-row={row.name}
      moreClassName="library-row-more"
    >
      <button
        type="button"
        className="library-row-open"
        disabled={!actions.opens(row)}
        onClick={() => actions.open(row)}
      >
        <span className="library-row-icon">
          <FileGlyph kind={row.kind} size={30} />
        </span>
        <span className="library-row-text">
          <span className="library-row-title">{title}</span>
          <span className="library-row-chat">
            {note}
            {row.chatTitle ?? kindNames[row.kind]}
          </span>
        </span>
        <span className="library-row-project">{project}</span>
        <span className="library-row-when">{when}</span>
      </button>
    </RowShell>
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
  investigation: "doc",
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

function Thumb({ kind, title }: { kind: LibraryKind; title: string }): ReactNode {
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
          <FileGlyph kind={kind} size={56} />
        </span>
      )
  }
}

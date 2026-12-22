import { useRef, useState, type HTMLAttributes, type ReactNode } from "react"
import { useClipboardWrite } from "../../../conversation"
import { openSettings } from "../../settings"
import { DesktopIcon, type DesktopIconRole } from "../../ui/icons"
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuTrigger,
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
  MenuSeparator,
  MenuSub,
  MenuSubContent,
  MenuSubTrigger,
  useAfterMenuCloses,
} from "../../ui/menu"
import { useRaiseFailure, useResolveFailure } from "../../toasts"
import { artifactTitleOf } from "../../workspace/model/artifacts"
import { useOutputsMenu } from "../../workspace/ui/chat-views/outputs-menu"
import type { PageLink } from "../../publish/model/page"
import { folderKey } from "../model/library-folders"
import { fileOf, sessionOf, type LibraryRow } from "../model/library-row"
import { copyOfRow, pageOfRow } from "../model/library-where"
import { rowActions, type RowAction } from "../model/row-actions"
import { RenameArtifact } from "./rename-artifact"
import type { LibraryShelf } from "./use-library-shelf"

export interface RowActions {
  readonly open: (row: LibraryRow) => void
  readonly opens: (row: LibraryRow) => boolean
  readonly goToChat: (row: LibraryRow) => void
  readonly deleted: () => void
  readonly pageSettings?: (page: PageLink) => void
}

const copyFailure = "library:copy-link"
const movesInline = 3
const artifactDrag = "application/x-nessa-artifact"

export function RowShell({
  row,
  actions,
  shelf,
  moreClassName,
  children,
  ...props
}: Omit<HTMLAttributes<HTMLDivElement>, "onDragStart" | "onDragEnd" | "draggable"> & {
  row: LibraryRow
  actions: RowActions
  shelf: LibraryShelf
  moreClassName: string
  children: ReactNode
}) {
  const { folders, tiles } = shelf
  const session = sessionOf(row)
  const after = useAfterMenuCloses()
  const [renaming, setRenaming] = useState<string | null>(null)
  const more = useRef<HTMLButtonElement>(null)
  const { menu, dialogs } = useOutputsMenu({
    gatewayId: row.gatewayId,
    sessionId: session,
    file: fileOf(row),
    refresh: false,
    onDeleted: actions.deleted,
  })
  const items = (
    <>
      <RowItems
        row={row}
        actions={actions}
        shelf={shelf}
        rename={after.choose(() => {
          more.current?.focus()
          setRenaming(row.name)
        })}
      />
      {menu ? <MenuSeparator /> : null}
      {menu}
    </>
  )
  const { pending } = folders
  const moving =
    ((pending?.kind === "move" || pending?.kind === "renameArtifact") &&
      pending.artifact.gatewayId === row.gatewayId &&
      pending.artifact.artifactId === row.artifactId) ||
    undefined
  return (
    <>
      <ContextMenu onOpenChange={after.onOpenChange}>
        <ContextMenuTrigger asChild>
          <div
            {...props}
            data-pending={moving}
            draggable={
              (!folders.busy && tiles.some((folder) => folders.mayPlace(row, folder))) ||
              undefined
            }
            onDragStart={(event) => {
              event.dataTransfer.setData(artifactDrag, row.artifactId)
              event.dataTransfer.effectAllowed = "move"
              folders.carry(row)
            }}
            onDragEnd={() => folders.carry(null)}
          >
            {children}
            <DropdownMenu onOpenChange={after.onOpenChange}>
              <DropdownMenuTrigger asChild>
                <button
                  ref={more}
                  type="button"
                  className={moreClassName}
                  aria-label={`More for ${artifactTitleOf(row.name)}`}
                >
                  <DesktopIcon name="moreHorizontal" size={15} />
                </button>
              </DropdownMenuTrigger>
              <DropdownMenuContent
                align="end"
                className="library-row-menu"
                onCloseAutoFocus={after.onCloseAutoFocus}
              >
                {items}
              </DropdownMenuContent>
            </DropdownMenu>
          </div>
        </ContextMenuTrigger>
        <ContextMenuContent
          className="library-row-menu"
          onCloseAutoFocus={after.onCloseAutoFocus}
        >
          {items}
        </ContextMenuContent>
      </ContextMenu>
      {dialogs}
      {renaming !== null ? (
        <RenameArtifact
          name={renaming}
          onClose={() => setRenaming(null)}
          onRename={(name) => folders.renameArtifact(row, renaming, name)}
        />
      ) : null}
    </>
  )
}

function RowItems({
  row,
  actions,
  shelf: { folders, places },
  rename,
}: {
  row: LibraryRow
  actions: RowActions
  shelf: LibraryShelf
  rename: () => void
}) {
  const write = useClipboardWrite()
  const raise = useRaiseFailure()
  const resolve = useResolveFailure()
  const copy = async (url: string) => {
    try {
      await write?.(url)
      resolve(copyFailure)
    } catch {
      raise({
        key: copyFailure,
        title: "Couldn’t copy the link",
        body: "Try again in a moment.",
      })
    }
  }
  const groups = rowActions({
    opens: actions.opens(row),
    inChat: row.conversationId !== undefined,
    page: pageOfRow(row, places.known),
    copy: copyOfRow(row, places.known),
    moves: folders.movesOf(row),
    renames: folders.offered && row.reach !== "share",
    pageSettings: actions.pageSettings !== undefined,
    canCopy: write !== null,
  })
  const drawn = (action: RowAction): ReactNode => {
    switch (action.kind) {
      case "open":
        return item("open", "open", "Open", () => actions.open(row))
      case "chat":
        return item("chat", "newSession", "Go to chat", () => actions.goToChat(row))
      case "copyLink":
        return item("link", "copy", "Copy link", () => void copy(action.url))
      case "pageSettings":
        return item("page", "preferences", "Page settings", () =>
          actions.pageSettings?.(action.page),
        )
      case "sync":
        return item(
          "sync",
          action.on ? "cloudDevice" : "device",
          action.on ? "Sync" : "Keep only on this computer",
          () => places.sync(row, action.on),
          places.busy,
        )
      case "setUpSyncing":
        return item("sync", "cloudDevice", "Sync…", () => openSettings("accounts"))
      case "rename":
        return item("rename", "rename", "Rename", rename, folders.busy)
      case "moveOut":
        return item(
          "move-out",
          "folder",
          `Move out of ${action.folder.name}`,
          () => folders.move(row, null),
          folders.busy,
        )
      case "moveTo": {
        const moves = action.folders.map((folder) =>
          item(
            `move:${folderKey(folder)}`,
            "folder",
            action.folders.length > movesInline ? folder.name : `Move to ${folder.name}`,
            () => folders.move(row, folder),
            folders.busy,
          ),
        )
        return action.folders.length > movesInline ? (
          <MenuSub key="move">
            <MenuSubTrigger disabled={folders.busy}>
              <DesktopIcon name="folder" size={16} aria-hidden="true" />
              <span>Move to</span>
            </MenuSubTrigger>
            <MenuSubContent className="library-row-menu">{moves}</MenuSubContent>
          </MenuSub>
        ) : (
          moves
        )
      }
    }
  }
  return groups.map((group, at) => (
    <MenuGroupOf key={group[0]?.kind} separated={at > 0}>
      {group.map(drawn)}
    </MenuGroupOf>
  ))
}

function MenuGroupOf({
  separated,
  children,
}: {
  separated: boolean
  children: ReactNode
}) {
  return (
    <>
      {separated ? <MenuSeparator /> : null}
      {children}
    </>
  )
}

function item(
  key: string,
  icon: DesktopIconRole,
  label: string,
  run: () => void,
  disabled = false,
) {
  return (
    <MenuItem
      key={key}
      data-library-action={key.split(":")[0]}
      disabled={disabled}
      onSelect={run}
    >
      <DesktopIcon name={icon} size={16} aria-hidden="true" />
      <span className="library-menu-label">{label}</span>
    </MenuItem>
  )
}

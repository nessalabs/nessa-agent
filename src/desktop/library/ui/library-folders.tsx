import { artifactBounds } from "@nessa/client/internal"
import {
  useRef,
  useMemo,
  useState,
  type DragEvent,
  type ReactElement,
  type Ref,
} from "react"
import { Button } from "@nessa-ui/react/button"
import { FolderTile } from "@nessa-ui/react/folder-tile"
import { hueOf } from "../../ui/app-face/app-face"
import { GlassFolder } from "../../ui/folder/glass-folder"
import { DesktopIcon } from "../../ui/icons"
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuTrigger,
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
  MenuSeparator,
  MenuShortcut,
  useAfterMenuCloses,
} from "../../ui/menu"
import { useRaiseFailure, useResolveFailure } from "../../toasts"
import { artifactNamed } from "../../workspace/model/artifacts"
import { folderKey, newFolderName, type LibraryFolder } from "../model/library-folders"
import { sameFolder } from "../model/library-place"
import type { LibraryRow } from "../model/library-row"
import { nameFaultWords } from "./name-words"
import { useFocusKept } from "./use-focus-kept"
import { pendingOn } from "./use-library-folders"
import type { LibraryShelf } from "./use-library-shelf"

const nameRefused = "library:folder-name"

export interface LibraryMaking {
  readonly artifact?: () => void
  readonly copy?: () => void
  readonly folder?: () => void
  readonly busy?: boolean
}

export function folderMaking(shelf: LibraryShelf, clear: () => void): LibraryMaking {
  if (!shelf.folders.keepsFolders || shelf.place.folder !== null) return {}
  return {
    busy: shelf.folders.busy,
    folder: () => {
      clear()
      shelf.go({ type: "newFolder" })
    },
  }
}

export function artifactMaking(
  { folders }: LibraryShelf,
  open: ((row: LibraryRow) => void) | undefined,
): LibraryMaking {
  if (!folders.offered || open === undefined) return {}
  return { busy: folders.busy, artifact: () => folders.make(open) }
}

const makesNothing = (making: LibraryMaking) =>
  !making.artifact && !making.copy && !making.folder

function MakingItems({
  making,
  choose,
}: {
  making: LibraryMaking
  choose: (action: () => void) => () => void
}) {
  return (
    <>
      {making.artifact ? (
        <MenuItem
          data-library-new="artifact"
          disabled={making.busy ?? false}
          onSelect={choose(making.artifact)}
        >
          <DesktopIcon name="file" size={16} aria-hidden="true" />
          New artifact
        </MenuItem>
      ) : null}
      {making.copy ? (
        <MenuItem onSelect={choose(making.copy)}>
          <DesktopIcon name="copy" size={16} aria-hidden="true" />
          Copy from a link…
        </MenuItem>
      ) : null}
      {making.folder ? (
        <MenuItem
          data-library-new="folder"
          disabled={making.busy ?? false}
          onSelect={choose(making.folder)}
        >
          <DesktopIcon name="folderAdd" size={16} aria-hidden="true" />
          New folder
        </MenuItem>
      ) : null}
    </>
  )
}

export function LibraryArea({
  making,
  children,
}: {
  making: LibraryMaking
  children: ReactElement
}) {
  const after = useAfterMenuCloses()
  return (
    <ContextMenu onOpenChange={after.onOpenChange}>
      <ContextMenuTrigger
        asChild
        disabled={makesNothing(making)}
        onContextMenuCapture={(event) => {
          const { target, currentTarget } = event
          if (!(target instanceof Element)) return
          const typing = target.closest("input, textarea") !== null
          const floating = !currentTarget.contains(target)
          if (floating && !typing) event.preventDefault()
          if (floating || typing) event.stopPropagation()
        }}
      >
        {children}
      </ContextMenuTrigger>
      <ContextMenuContent onCloseAutoFocus={after.onCloseAutoFocus}>
        <MakingItems making={making} choose={after.choose} />
      </ContextMenuContent>
    </ContextMenu>
  )
}

export function LibraryAdd({
  making,
  button,
}: {
  making: LibraryMaking
  button?: Ref<HTMLButtonElement>
}) {
  const after = useAfterMenuCloses()
  if (makesNothing(making)) return null
  return (
    <DropdownMenu onOpenChange={after.onOpenChange}>
      <DropdownMenuTrigger asChild>
        <Button
          ref={button}
          variant="inverse"
          size="30"
          className="library-new"
          data-library-add=""
        >
          <DesktopIcon name="add" />
          New
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" onCloseAutoFocus={after.onCloseAutoFocus}>
        <MakingItems making={making} choose={after.choose} />
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

const typing = () =>
  document.activeElement?.matches('[data-slot="folder-tile-field"]') === true

function useFolderNaming(done: (name: string | null) => void) {
  const raise = useRaiseFailure()
  const resolve = useResolveFailure()
  const refused = useRef(false)
  const end = (name: string | null) => {
    refused.current = false
    done(name)
  }
  return {
    onRenameEnd: (typed: string | null) => {
      resolve(nameRefused)
      if (typed === null) return end(null)
      const { name, fault } = artifactNamed(typed, "", artifactBounds.nameBytes)
      if (fault === undefined) return end(name)
      raise({
        key: nameRefused,
        title: "Couldn’t use that name",
        body: nameFaultWords[fault],
      })
      if (typing()) refused.current = true
      else end(null)
    },
    onBlur: () => {
      if (refused.current && !typing()) end(null)
    },
  }
}

export function FolderGrid({ shelf }: { shelf: LibraryShelf }) {
  const { folders, tiles, place, go } = shelf
  const [over, setOver] = useState<string | null>(null)
  const naming = place.naming?.kind === "new"
  const newName = useFolderNaming((name) => {
    go({ type: "named" })
    folders.create(name)
  })
  const making = folders.pending?.kind === "create" ? folders.pending : null
  const drafting = naming || making !== null
  const focus = useFocusKept(
    useMemo(
      () => [...tiles.map(folderKey), ...(drafting ? ["draft"] : [])],
      [tiles, drafting],
    ),
  )
  const unread = folders.failed && (folders.busy || !shelf.narrowed)
  const note = unread ? (
    <p className="library-note library-folders-failed">
      Couldn’t read your folders.{" "}
      <button type="button" className="library-again" onClick={folders.retry}>
        Try again
      </button>
    </p>
  ) : null
  if (tiles.length === 0 && !drafting) return note
  return (
    <>
      {note}
      <ul
        role="list"
        aria-label="Folders"
        className="library-own-folders"
        data-library-own-folders
        {...focus}
      >
        {tiles.map((folder) => (
          <Folder
            key={folderKey(folder)}
            folder={folder}
            shelf={shelf}
            over={over === folderKey(folder)}
            onOver={setOver}
          />
        ))}
        {naming ? (
          <li onBlur={newName.onBlur}>
            <FolderTile
              name={newFolderName}
              icon={<GlassFolder hue={null} />}
              renaming
              onRenameEnd={newName.onRenameEnd}
            />
          </li>
        ) : making ? (
          <li>
            <FolderTile
              name={making.name}
              icon={<GlassFolder hue={hueOf(making.name)} />}
              aria-disabled
              aria-busy
            />
          </li>
        ) : null}
      </ul>
    </>
  )
}

function Folder({
  folder,
  shelf: { folders, place, go },
  over,
  onOver,
}: {
  folder: LibraryFolder
  shelf: LibraryShelf
  over: boolean
  onOver: (key: string | null) => void
}) {
  const after = useAfterMenuCloses()
  const pending = pendingOn(folders.pending, folder)
  const { naming } = place
  const from =
    naming?.kind === "rename" && sameFolder(naming.folder, folder) ? naming.from : null
  const newName = useFolderNaming((next) => {
    go({ type: "named" })
    if (next !== null && from !== null && next !== from)
      folders.rename(folder, from, next)
  })
  const name = pending?.kind === "rename" ? pending.name : folder.name
  const rename = () => go({ type: "renameFolder", folder })
  const remove = () => folders.remove(folder)
  const canDrop = folders.mayDrop(folder)
  const leave = (event: DragEvent<HTMLButtonElement>) => {
    const { relatedTarget, currentTarget } = event
    if (!(relatedTarget instanceof Node) || !currentTarget.contains(relatedTarget))
      onOver(null)
  }
  return (
    <li onBlur={newName.onBlur}>
      <ContextMenu onOpenChange={after.onOpenChange}>
        <ContextMenuTrigger asChild>
          <FolderTile
            name={name}
            icon={<GlassFolder hue={hueOf(name)} />}
            data-library-own-folder={folder.name}
            aria-busy={pending !== null || undefined}
            renaming={from !== null}
            onRenameEnd={newName.onRenameEnd}
            dropTarget={over && canDrop}
            aria-keyshortcuts="F2 Delete Meta+Backspace"
            onClick={() => go({ type: "folder", folder })}
            onKeyDown={(event) => {
              if (folders.busy || event.repeat) return
              if (event.key === "F2") rename()
              else if (
                event.key === "Delete" ||
                (event.metaKey && event.key === "Backspace")
              )
                remove()
              else return
              event.preventDefault()
            }}
            onDragOver={(event) => {
              if (!canDrop) return
              event.preventDefault()
              event.dataTransfer.dropEffect = "move"
              onOver(folderKey(folder))
            }}
            onDragLeave={leave}
            onDrop={(event) => {
              onOver(null)
              if (!canDrop || !folders.carried) return
              event.preventDefault()
              folders.move(folders.carried, folder)
            }}
          />
        </ContextMenuTrigger>
        <ContextMenuContent onCloseAutoFocus={after.onCloseAutoFocus}>
          <MenuItem onSelect={() => go({ type: "folder", folder })}>
            <DesktopIcon name="open" size={16} aria-hidden="true" />
            Open
          </MenuItem>
          <MenuItem disabled={folders.busy} onSelect={after.choose(rename)}>
            <DesktopIcon name="rename" size={16} aria-hidden="true" />
            Rename
            <MenuShortcut>F2</MenuShortcut>
          </MenuItem>
          <MenuSeparator />
          <MenuItem disabled={folders.busy} onSelect={remove}>
            <DesktopIcon name="delete" size={16} aria-hidden="true" />
            Delete folder
          </MenuItem>
        </ContextMenuContent>
      </ContextMenu>
    </li>
  )
}

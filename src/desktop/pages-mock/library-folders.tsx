import { useState, type ReactElement, type ReactNode } from "react"
import { DropdownMenuItem } from "@nessa-ui/react/dropdown-menu"
import { DesktopIcon } from "../ui/icons"
import { IconButton } from "../ui/icon-button"
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuTrigger,
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
  MenuSeparator,
} from "../ui/menu"
import { statusOf, useCloudActions } from "./cloud-status"
import { ArtifactGlyph } from "../workspace/ui/artifacts/artifact-glyph"
import { openBlank } from "./artifact-tabs"
import { pagesMockOn } from "./flag"
import { mockState, setMock, useMock, type OwnFolder } from "./model"
import { untitledIds } from "./sample-ids"
import "./publish.css"

const carried = "application/x-nessa-artifact"

export function newFolder(place: string, holds: readonly string[] = []) {
  const { folders, opened } = mockState()
  const id = `folder-${opened}`
  setMock({
    opened: opened + 1,
    folders: [...folders, { id, name: "", place, holds }],
    naming: id,
    folder: null,
  })
}

function move(artifact: string, to: string | null) {
  setMock({
    folders: mockState().folders.map((each) => {
      const holds = each.holds.filter((held) => held !== artifact)
      return { ...each, holds: each.id === to ? [...holds, artifact] : holds }
    }),
  })
}

export function useOwnFolder(): OwnFolder | undefined {
  return useMock((state) => state.folders.find((each) => each.id === state.folder))
}

export function useArranged<T extends { readonly artifactId: string }>(
  rows: readonly T[],
  flat: boolean,
): readonly T[] {
  const folders = useMock((state) => state.folders)
  const made = useMock((state) => state.made)
  const own = useOwnFolder()
  const where = useMock((state) => state.where)
  const all = useMock((state) => state)
  if (!pagesMockOn) return rows
  return rows.filter(({ artifactId }) => {
    if (all.erased.includes(artifactId)) return false
    if (untitledIds.includes(artifactId) && !made.includes(artifactId)) return false
    if (all.browser !== null && statusOf(all, artifactId) === "here") return false
    if (where !== "any" && statusOf(all, artifactId) !== where) return false
    if (own) return own.holds.includes(artifactId)
    return (
      flat || where !== "any" || !folders.some((each) => each.holds.includes(artifactId))
    )
  })
}

function CreateItems({ onFolder }: { onFolder: () => void }) {
  return (
    <>
      <MenuItem onSelect={() => void openBlank()}>
        <ArtifactGlyph kind="document" />
        New artifact
      </MenuItem>
      <MenuItem onSelect={onFolder}>
        <DesktopIcon name="folder" />
        New folder
      </MenuItem>
    </>
  )
}

export function LibraryMenu({
  onFolder,
  children,
}: {
  onFolder: () => void
  children: ReactElement
}) {
  const web = useMock((state) => state.browser !== null)
  if (!pagesMockOn || web) return children
  return (
    <ContextMenu>
      <ContextMenuTrigger asChild>{children}</ContextMenuTrigger>
      <ContextMenuContent>
        <CreateItems onFolder={onFolder} />
      </ContextMenuContent>
    </ContextMenu>
  )
}

export function LibraryAdd({ onFolder }: { onFolder: () => void }) {
  const web = useMock((state) => state.browser !== null)
  if (!pagesMockOn || web) return null
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <IconButton icon="add" label="New" />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end">
        <CreateItems onFolder={onFolder} />
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

export function OwnFolders({ place, query }: { place: string; query: string }) {
  const folders = useMock((state) => state.folders)
  const anywhere = useMock((state) => state.where === "any")
  const wanted = query.trim().toLocaleLowerCase()
  const shown = folders.filter(
    (each) => each.place === place && each.name.toLocaleLowerCase().includes(wanted),
  )
  if (shown.length === 0 || !anywhere) return null
  return (
    <ul className="pm-folders" aria-label="Folders">
      {shown.map((each) => (
        <li key={each.id}>
          <FolderTile folder={each} />
        </li>
      ))}
    </ul>
  )
}

function FolderTile({ folder }: { folder: OwnFolder }) {
  const naming = useMock((state) => state.naming === folder.id)
  const [over, setOver] = useState(false)
  if (naming) return <FolderName folder={folder} />
  return (
    <ContextMenu>
      <ContextMenuTrigger asChild>
        <button
          type="button"
          className="pm-folder"
          data-over={over || undefined}
          onClick={() => setMock({ folder: folder.id })}
          onDragOver={(event) => {
            if (!event.dataTransfer.types.includes(carried)) return
            event.preventDefault()
            setOver(true)
          }}
          onDragLeave={() => setOver(false)}
          onDrop={(event) => {
            setOver(false)
            move(event.dataTransfer.getData(carried), folder.id)
          }}
        >
          <DesktopIcon name="folder" />
          <span>{folder.name}</span>
          <small className="pm-number">{folder.holds.length || null}</small>
        </button>
      </ContextMenuTrigger>
      <ContextMenuContent>
        <MenuItem onSelect={() => setMock({ naming: folder.id })}>Rename</MenuItem>
        <MenuSeparator />
        <MenuItem
          onSelect={() =>
            setMock({
              folders: mockState().folders.filter((each) => each.id !== folder.id),
            })
          }
        >
          Delete folder
        </MenuItem>
      </ContextMenuContent>
    </ContextMenu>
  )
}

function FolderName({ folder }: { folder: OwnFolder }) {
  const [name, setName] = useState(folder.name || "New folder")
  const done = () =>
    setMock({
      naming: null,
      folders: mockState().folders.map((each) =>
        each.id === folder.id
          ? { ...each, name: name.trim() || folder.name || "New folder" }
          : each,
      ),
    })
  return (
    <div className="pm-folder">
      <DesktopIcon name="folder" />
      <input
        ref={focusSoon}
        aria-label="Folder name"
        value={name}
        onChange={(event) => setName(event.target.value)}
        onBlur={done}
        onKeyDown={(event) => {
          if (event.key === "Enter" || event.key === "Escape") event.currentTarget.blur()
        }}
      />
    </div>
  )
}

function focusSoon(input: HTMLInputElement | null) {
  if (!input) return
  const wait = window.setTimeout(() => {
    input.focus()
    input.select()
  }, 60)
  return () => window.clearTimeout(wait)
}

function useMoves(id: string) {
  const folders = useMock((state) => state.folders)
  const web = useMock((state) => state.browser !== null)
  if (!pagesMockOn || web) return []
  const inside = folders.find((each) => each.holds.includes(id))
  return [
    ...folders
      .filter((each) => each !== inside && each.name !== "")
      .map((each) => ({
        key: each.id,
        label: `Move to ${each.name}`,
        run: () => move(id, each.id),
      })),
    ...(inside
      ? [
          {
            key: "out",
            label: `Move out of ${inside.name}`,
            run: () => move(id, null),
          },
        ]
      : []),
  ]
}

export function MoveItems({ id }: { id: string }) {
  return useMoves(id).map((each) => (
    <DropdownMenuItem key={each.key} onSelect={each.run}>
      <DesktopIcon name="folder" size={16} aria-hidden="true" />
      <span>{each.label}</span>
    </DropdownMenuItem>
  ))
}

export function Movable({
  id,
  onOpen,
  children,
}: {
  id: string
  onOpen: () => void
  children: ReactNode
}) {
  const moves = useMoves(id)
  const actions = useCloudActions(id)
  if (!pagesMockOn) return children
  return (
    <ContextMenu>
      <ContextMenuTrigger asChild>
        <div
          draggable
          onDragStart={(event) => {
            event.dataTransfer.setData(carried, id)
            event.dataTransfer.effectAllowed = "move"
          }}
        >
          {children}
        </div>
      </ContextMenuTrigger>
      <ContextMenuContent>
        <MenuItem onSelect={onOpen}>
          <DesktopIcon name="open" />
          Open
        </MenuItem>
        {actions.map((each) => (
          <MenuItem key={each.key} onSelect={each.run}>
            {each.icon}
            {each.label}
          </MenuItem>
        ))}
        {moves.map((each) => (
          <MenuItem key={each.key} onSelect={each.run}>
            <DesktopIcon name="folder" />
            {each.label}
          </MenuItem>
        ))}
      </ContextMenuContent>
    </ContextMenu>
  )
}

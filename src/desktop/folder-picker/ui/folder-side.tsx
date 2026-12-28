import { useRef } from "react"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuRadioGroup,
  MenuRadioItem,
} from "../../ui/menu"
import { DesktopIcon, type DesktopIconRole } from "../../ui/icons"
import type { FolderPlaceKind } from "../application/ports"
import type { PickerMachine } from "../model/picker-machines"
import type { Places } from "./use-folder-view"

export interface ProjectFolder {
  readonly name: string
  readonly path: string
}

const placeRowHeight = 32

const placeIcons: Readonly<Record<FolderPlaceKind, DesktopIconRole>> = {
  home: "home",
  desktop: "desktopPlace",
  documents: "documentsPlace",
  downloads: "downloadsPlace",
}

export function FolderSide({
  machines,
  machineId,
  onMachine,
  onMoved,
  places,
  room,
  projects,
  shown,
  onVisit,
}: {
  machines: readonly PickerMachine[]
  machineId: string
  onMachine: (machineId: string) => void
  onMoved: () => void
  places: Places
  room: number
  projects: readonly ProjectFolder[]
  shown: string | null
  onVisit: (path: string) => void
}) {
  const moved = useRef(false)
  const machine = machines.find((each) => each.machineId === machineId)
  const row = (name: string, path: string, icon: DesktopIconRole) => (
    <button
      key={path}
      type="button"
      title={path}
      aria-current={path === shown || undefined}
      onClick={() => onVisit(path)}
    >
      <DesktopIcon name={icon} size={18} />
      <span>{name}</span>
    </button>
  )
  return (
    <nav className="folder-side" aria-label="Places">
      <div className="folder-places">
        {places.kind === "refused" ? null : (
          <>
            <p>Favorites</p>
            <div
              className="folder-favorites"
              style={{ minHeight: room * placeRowHeight }}
            >
              {places.kind === "ready"
                ? places.items.map(({ kind, name, path }) =>
                    row(name, path, placeIcons[kind]),
                  )
                : null}
            </div>
          </>
        )}
        {projects.length > 0 && (places.kind !== "loading" || room > 0) ? (
          <>
            <p>Projects</p>
            {projects.map(({ name, path }) => row(name, path, "folder"))}
          </>
        ) : null}
      </div>
      <div className="folder-machine">
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <button
              type="button"
              aria-label={`Location: ${machine?.name ?? "not connected"}`}
            >
              <DesktopIcon name={machine?.cloud ? "cloudDevice" : "device"} size={18} />
              <span>{machine?.name ?? "Not connected"}</span>
              <DesktopIcon name="chevronDown" size={13} />
            </button>
          </DropdownMenuTrigger>
          <DropdownMenuContent
            side="top"
            align="start"
            aria-label="Location"
            data-folder-machines=""
            onCloseAutoFocus={(event) => {
              if (!moved.current) return
              moved.current = false
              event.preventDefault()
              onMoved()
            }}
          >
            <MenuRadioGroup
              value={machineId}
              onValueChange={(next) => {
                moved.current = true
                onMachine(next)
              }}
            >
              {machines.map((each) => (
                <MenuRadioItem key={each.machineId} value={each.machineId}>
                  <span className="folder-machine-choice">
                    {each.name}
                    {each.about === undefined ? null : <small>{each.about}</small>}
                  </span>
                </MenuRadioItem>
              ))}
            </MenuRadioGroup>
          </DropdownMenuContent>
        </DropdownMenu>
      </div>
    </nav>
  )
}

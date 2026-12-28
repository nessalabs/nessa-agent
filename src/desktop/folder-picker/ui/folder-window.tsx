import { useMemo, useRef, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { SearchField } from "@nessa-ui/react/search-field"
import {
  SegmentedControl,
  SegmentedControlOption,
} from "@nessa-ui/react/segmented-control"
import { dayLabel } from "../../model/day-label"
import { IconButton } from "../../ui/icon-button"
import { DesktopIcon } from "../../ui/icons"
import type { MachineFoldersSource } from "../application/ports"
import {
  back,
  canGoBack,
  canGoForward,
  choiceState,
  chosenFolder,
  forward,
  goTo,
  lastName,
  listedAt,
  pathTo,
  refusalNotes,
  shortenedPath,
  shownFolder,
  visit,
} from "../model/folder-view"
import { FolderGlyph } from "./folder-glyph"
import { FolderRows, type FolderLayout } from "./folder-rows"
import type { PickerMachine } from "../model/picker-machines"
import { FolderSide, type ProjectFolder } from "./folder-side"
import { useFolderView } from "./use-folder-view"
import { ViewGlyph } from "./view-glyph"
import "./folder-window.css"

export interface PickedFolder {
  readonly machine: PickerMachine
  readonly path: string
}

const layouts: readonly { readonly id: FolderLayout; readonly label: string }[] = [
  { id: "icons", label: "As icons" },
  { id: "list", label: "As a list" },
  { id: "columns", label: "As columns" },
]

export default function FolderWindow({
  source,
  machines,
  projects = () => [],
  asks,
  start,
  onChoose,
  onCancel,
  onFocusReturn,
  now,
}: {
  source: MachineFoldersSource
  machines: readonly PickerMachine[]
  projects?: (machineId: string) => readonly ProjectFolder[]
  asks?: string
  start: { readonly machineId: string; readonly path?: string }
  onChoose: (picked: PickedFolder) => void
  onCancel: () => void
  onFocusReturn?: (event: Event) => void
  now: number
}) {
  const area = useRef<HTMLDivElement>(null)
  const [layout, setLayout] = useState<FolderLayout>("columns")
  const view = useFolderView(source, start)
  const { spot, trail, listings, machineId, words, fresh } = view
  const machine = machines.find((each) => each.machineId === machineId)
  const searching = words.trim() !== ""
  const shown = spot === null ? null : shownFolder(spot)
  const chosen = spot === null ? null : chosenFolder(spot)
  const naming = fresh !== null
  const steps = useMemo(
    () =>
      spot === null ? [] : shortenedPath(pathTo(naming ? { ...spot, pick: null } : spot)),
    [spot, naming],
  )
  const choice = choiceState(spot, listings)
  const { found } = view
  const sought =
    !searching ||
    (found?.kind === "found" && found.entries.some(({ path }) => path === chosen))
  const mayChoose = machine !== undefined && choice === "ready" && !naming && sought
  const note =
    fresh?.refused ??
    (machine !== undefined &&
    !naming &&
    spot?.pick != null &&
    choice !== "none" &&
    choice !== "loading" &&
    choice !== "ready"
      ? choice
      : null)
  const choose = () => {
    if (machine === undefined || chosen === null || !mayChoose) return
    const path = listedAt(listings, machineId, chosen)?.path ?? chosen
    onChoose({ machine, path })
  }
  const looksIn = view.home === undefined ? "" : lastName(view.home)

  return (
    <Dialog
      open
      size="full"
      title={asks ?? "Choose a folder"}
      titleHidden
      showCloseButton={false}
      initialFocus={area}
      className="folder-window"
      onCloseAutoFocus={onFocusReturn}
      onOpenChange={(open) => {
        if (!open) onCancel()
      }}
      onEscapeKeyDown={(event) => {
        if ((searching || fresh !== null) && event.target instanceof HTMLInputElement)
          event.preventDefault()
      }}
      data-folder-window=""
    >
      <div className="folder-sheet">
        <FolderSide
          machines={machines}
          machineId={machineId}
          onMachine={view.chooseMachine}
          onMoved={() => area.current?.focus()}
          places={view.places}
          room={view.placesRoom}
          projects={projects(machineId)}
          shown={
            searching ? null : layout === "columns" ? (spot?.columns[0] ?? null) : shown
          }
          onVisit={(path) => {
            view.search("")
            view.move((all) => visit(all, machineId, path))
          }}
        />
        <div className="folder-main">
          {asks ? <p className="folder-asks">{asks}</p> : null}
          <div className="folder-bar">
            <div className="folder-steps">
              <IconButton
                shape="pill"
                tone="ink"
                icon="chevronLeft"
                label="Back"
                disabled={trail === null || !canGoBack(trail)}
                onClick={() => view.move(back)}
              />
              <IconButton
                shape="pill"
                tone="ink"
                icon="chevronRight"
                label="Forward"
                disabled={trail === null || !canGoForward(trail)}
                onClick={() => view.move(forward)}
              />
            </div>
            <h2>
              {searching
                ? `Searching ${looksIn}`
                : shown === null
                  ? machine?.name
                  : lastName(shown)}
            </h2>
            <SegmentedControl
              variant="glass"
              aria-label="View"
              value={layout}
              onValueChange={(next) => {
                const picked = layouts.find(({ id }) => id === next)
                if (picked) setLayout(picked.id)
              }}
            >
              {layouts.map(({ id, label }) => (
                <SegmentedControlOption
                  key={id}
                  value={id}
                  aria-label={label}
                  title={label}
                >
                  <ViewGlyph layout={id} />
                </SegmentedControlOption>
              ))}
            </SegmentedControl>
            <SearchField
              size="sm"
              className="folder-search"
              aria-label={`Search ${looksIn}`}
              placeholder="Search"
              value={words}
              onValueChange={view.search}
            />
          </div>
          <FolderRows
            area={area}
            view={view}
            connected={machine !== undefined}
            layout={layout}
            dayLabel={(ms) => dayLabel(ms, now)}
            onChoose={choose}
          />
          <ol className="folder-path" aria-label="Path">
            {steps.map((step, at) => (
              <li key={step?.path ?? "between"}>
                {at > 0 ? <DesktopIcon name="chevronRight" size={10} /> : null}
                {step === null ? (
                  <span aria-label="More folders">…</span>
                ) : (
                  <button
                    type="button"
                    title={step.path}
                    onClick={() => {
                      view.search("")
                      view.move((all) => goTo(all, step.path))
                    }}
                  >
                    {at === 0 ? (
                      <DesktopIcon
                        name={machine?.cloud ? "cloudDevice" : "device"}
                        size={13}
                      />
                    ) : (
                      <FolderGlyph size={14} />
                    )}
                    <span>
                      {at === 0 ? (machine?.name ?? "Not connected") : step.name}
                    </span>
                  </button>
                )}
              </li>
            ))}
          </ol>
          <div className="folder-foot">
            <Button
              variant="secondary"
              size="sm"
              disabled={
                machine === undefined ||
                spot === null ||
                naming ||
                listedAt(listings, spot.machineId, shownFolder(spot)) === undefined
              }
              onClick={view.startFolder}
            >
              New folder
            </Button>
            <p role="alert">{note === null ? "" : refusalNotes[note]}</p>
            <Button
              variant="secondary"
              size="sm"
              onMouseDown={(event) => event.preventDefault()}
              onClick={() => {
                view.dropFolder()
                onCancel()
              }}
            >
              Cancel
            </Button>
            <Button size="sm" disabled={!mayChoose} onClick={choose}>
              Choose
            </Button>
          </div>
        </div>
      </div>
    </Dialog>
  )
}

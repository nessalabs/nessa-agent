import { useEffect, useRef, useState, type KeyboardEvent } from "react"
import { Input } from "@nessa-ui/react/input"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { Kbd } from "@nessa-ui/react/kbd"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
} from "../../../ui/menu"
import { isMac } from "../../../adapters/platform"
import { useOffersTeams } from "../../../settings"
import { ChoosingFolder } from "../../../folder-picker/ui/choosing-folder"
import { useCanChooseFolder } from "../../../folder-picker/ui/use-picker-machines"
import { NewProjectIssueSource } from "../../../issues/ui/issue-source"
import { OwnerChoices, type OwnerChoice } from "../../../teams"
import { DesktopIcon } from "../../../ui/icons"
import type { ChannelCreation } from "../../application/workspace-state"
import {
  addChannelResources,
  closeChannelCreation,
  createChannel,
  draftChannel,
  readChannelOwners,
  removeChannelResource,
  watchChannelDrops,
} from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectChannelMaking, selectChannels } from "../../adapters/store/selectors"
import { pinProject } from "../../../issues/ui/pinned-projects"
import {
  canCreate,
  channelRules,
  failureText,
  nameFits,
  notesFit,
  pathName,
  type OwnerOption,
} from "../../model/channel-draft"
import { LOCAL_GATEWAY_ID } from "../../model/gateway-id"
import { ProjectFolder } from "./project-folder"
import "./new-project-dialog.css"
import { composing } from "../../../../dom/composing"

const createChord = isMac ? "⌘↩" : "Ctrl ↩"

function ownerChoices(owners: readonly OwnerOption[]): readonly OwnerChoice[] {
  return owners.map((each) => ({
    owner: each.owner,
    name: each.name ?? "Just you",
    ...(each.name === null ? {} : { people: each.people }),
  }))
}

function useDrops(watching: boolean): boolean {
  const dispatch = useWorkspaceDispatch()
  const [over, setOver] = useState(false)
  useEffect(() => {
    if (!watching) return
    const stop = dispatch(watchChannelDrops({ dragging: setOver }))
    return () => {
      stop()
      setOver(false)
    }
  }, [dispatch, watching])
  return watching && over
}

export default function NewProjectDialog({ flow }: { flow: ChannelCreation }) {
  const dispatch = useWorkspaceDispatch()
  const known = useWorkspaceSelector(selectChannels).map((channel) => channel.id)
  const making = useWorkspaceSelector(selectChannelMaking)
  const { draft, creating } = flow
  const [choosing, setChoosing] = useState(false)
  const machineId = draft.gatewayId ?? LOCAL_GATEWAY_ID
  const canChooseFolder = useCanChooseFolder(machineId)
  const nameField = useRef<HTMLInputElement>(null)
  const teams = useOffersTeams()
  useEffect(() => {
    if (teams) void dispatch(readChannelOwners())
  }, [dispatch, teams, flow.opening])
  useEffect(() => {
    if (!draft.coordinator) dispatch(draftChannel({ change: { coordinator: true } }))
  }, [dispatch, draft.coordinator])
  const over = useDrops(!creating)
  const landing = flow.landing.length > 0
  const ready = canCreate(draft) && !creating && !landing

  const create = () => {
    if (!ready) return
    void dispatch(createChannel()).then((made) => {
      if (made) pinProject(made, known)
    })
  }

  const onKeyDown = (event: KeyboardEvent) => {
    if (composing(event) || event.defaultPrevented) return
    if (event.key === "Enter" && (isMac ? event.metaKey : event.ctrlKey)) {
      event.preventDefault()
      create()
    }
  }

  const folder = draft.folder
  const picked = draft.owner ?? flow.owners[0]?.owner
  const notice = flow.failure
    ? failureText(flow.failure)
    : !nameFits(draft.name)
      ? `Names can be up to ${channelRules.maxNameChars} characters.`
      : !notesFit(draft.notes)
        ? `Instructions can be up to ${channelRules.maxNotesBytes / 1024} KB.`
        : null
  return (
    <>
      <Dialog
        open
        size="md"
        title="New project"
        className="new-project"
        onOpenChange={(open) => {
          if (!open && !creating) dispatch(closeChannelCreation())
        }}
        onKeyDown={onKeyDown}
        onOpenAutoFocus={(event) => {
          event.preventDefault()
          nameField.current?.focus()
        }}
        footer={
          <div className="new-project-foot">
            <span className="new-project-failure" role="status">
              {notice}
            </span>
            <Button
              variant="tinted"
              size="30"
              disabled={creating}
              onClick={() => dispatch(closeChannelCreation())}
            >
              Cancel
            </Button>
            <Button variant="inverse" size="30" disabled={!ready} onClick={create}>
              {creating ? "Creating…" : "Create project"}
              <Kbd className="new-project-kbd">{createChord}</Kbd>
            </Button>
          </div>
        }
      >
        <div className="new-project-body">
          <Input
            ref={nameField}
            className="new-project-name"
            aria-label="Name"
            placeholder="Project name"
            value={draft.name}
            disabled={creating}
            onChange={(event) =>
              dispatch(
                draftChannel({
                  change: { name: event.target.value.replace(/\n/g, " ") },
                }),
              )
            }
            onKeyDown={(event) => {
              if (composing(event)) return
              if (event.key === "Enter" && !event.metaKey && !event.ctrlKey) {
                event.preventDefault()
                create()
              }
            }}
          />
          <textarea
            data-text-field=""
            className="new-project-notes"
            aria-label="Instructions"
            placeholder="Instructions or links for its agents (optional)"
            data-over={over || undefined}
            value={draft.notes}
            rows={4}
            disabled={creating}
            onChange={(event) =>
              dispatch(draftChannel({ change: { notes: event.target.value } }))
            }
          />
          {draft.resources.length > 0 ? (
            <ul className="new-project-resources">
              {draft.resources.map((path) => (
                <li key={path} className="new-project-resource">
                  <DesktopIcon name="file" size={14} />
                  <span className="new-project-resource-name" title={path}>
                    {pathName(path)}
                  </span>
                  <button
                    type="button"
                    aria-label={`Remove ${pathName(path)}`}
                    disabled={creating}
                    onClick={() => dispatch(removeChannelResource({ path }))}
                  >
                    <DesktopIcon name="close" size={10} />
                  </button>
                </li>
              ))}
            </ul>
          ) : null}
          {landing || flow.leftOut > 0 ? (
            <p className="new-project-hint" role="status">
              {landing
                ? "Adding what you dropped…"
                : `${flow.leftOut === 1 ? "One didn’t" : `${flow.leftOut} didn’t`} fit: a project holds up to ${channelRules.maxResources} files and folders.`}
            </p>
          ) : null}
          {making.pickable || canChooseFolder || making.sources ? (
            <div className="new-project-options">
              {making.pickable ? (
                <DropdownMenu>
                  <DropdownMenuTrigger asChild>
                    <Button
                      variant="plain"
                      size="sm"
                      className="new-project-add"
                      disabled={creating}
                    >
                      <DesktopIcon name="attach" size={14} />
                      Add
                    </Button>
                  </DropdownMenuTrigger>
                  <DropdownMenuContent align="start" sideOffset={6}>
                    <MenuItem
                      onSelect={() =>
                        void dispatch(addChannelResources({ kind: "files" }))
                      }
                    >
                      Files…
                    </MenuItem>
                    <MenuItem
                      onSelect={() =>
                        void dispatch(addChannelResources({ kind: "folders" }))
                      }
                    >
                      Folders…
                    </MenuItem>
                  </DropdownMenuContent>
                </DropdownMenu>
              ) : null}
              {canChooseFolder ? (
                <ProjectFolder
                  folder={draft.folder}
                  disabled={creating}
                  onChoose={() => setChoosing(true)}
                  onNew={() => dispatch(draftChannel({ change: { folder: null } }))}
                />
              ) : null}
              {making.sources ? (
                <NewProjectIssueSource
                  gatewayId={machineId}
                  repository={draft.issues?.repository}
                  disabled={creating}
                  onChange={(repository) =>
                    dispatch(
                      draftChannel({
                        change: {
                          issues: repository ? { kind: "github", repository } : undefined,
                        },
                      }),
                    )
                  }
                />
              ) : null}
            </div>
          ) : null}
          {flow.owners.length > 1 ? (
            <div>
              <OwnerChoices
                label="Who should own it?"
                choices={ownerChoices(flow.owners)}
                picked={picked}
                disabled={creating}
                onPick={(owner) =>
                  dispatch(
                    draftChannel({
                      change: { owner: owner.kind === "person" ? undefined : owner },
                    }),
                  )
                }
              />
            </div>
          ) : null}
        </div>
      </Dialog>
      {choosing ? (
        <ChoosingFolder
          asks="Where should this project's agents work?"
          on={machineId}
          start={{ machineId, path: folder ?? undefined }}
          onDone={(chosen) => {
            setChoosing(false)
            if (chosen) dispatch(draftChannel({ change: { folder: chosen.path } }))
          }}
        />
      ) : null}
    </>
  )
}

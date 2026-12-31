import { useEffect, useRef, useState, type KeyboardEvent } from "react"
import { Input } from "@nessa-ui/react/input"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { Kbd } from "@nessa-ui/react/kbd"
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
import { withLink } from "./project-links"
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
  const [link, setLink] = useState("")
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

  const addLink = (text: string): boolean => {
    const notes = withLink(draft.notes, text)
    if (notes === null) return false
    dispatch(draftChannel({ change: { notes } }))
    return true
  }

  const onKeyDown = (event: KeyboardEvent) => {
    if (composing(event)) return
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
        size="lg"
        title="New project"
        description="Every project gets a coordinator. Its threads open as tabs."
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
          <label className="new-project-field">
            <span className="new-project-label">Name</span>
            <Input
              ref={nameField}
              className="new-project-name"
              placeholder="nessa-agent"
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
          </label>
          <label className="new-project-field">
            <span className="new-project-label">Instructions</span>
            <textarea
              className="new-project-field-box new-project-notes"
              placeholder="What the coordinator should know about this project"
              value={draft.notes}
              rows={4}
              disabled={creating}
              onChange={(event) =>
                dispatch(draftChannel({ change: { notes: event.target.value } }))
              }
            />
          </label>
          <div className="new-project-field">
            <span className="new-project-label">
              Resources <span className="new-project-optional">optional</span>
            </span>
            <div className="new-project-drop" data-over={over || undefined}>
              <DesktopIcon name="attach" size={15} />
              <input
                className="new-project-link"
                aria-label="Paste a link"
                placeholder={
                  landing
                    ? "Adding what you dropped…"
                    : making.pickable
                      ? "Drop files or folders, or paste a link"
                      : "Paste a link"
                }
                value={link}
                disabled={creating}
                onChange={(event) => setLink(event.target.value)}
                onKeyDown={(event) => {
                  if (event.key !== "Enter" || composing(event)) return
                  event.preventDefault()
                  event.stopPropagation()
                  if (addLink(link)) setLink("")
                }}
                onPaste={(event) => {
                  if (!addLink(event.clipboardData.getData("text"))) return
                  event.preventDefault()
                }}
              />
              {making.pickable ? (
                <>
                  <button
                    type="button"
                    className="new-project-text-button"
                    disabled={creating}
                    onClick={() => void dispatch(addChannelResources({ kind: "files" }))}
                  >
                    Files
                  </button>
                  <button
                    type="button"
                    className="new-project-text-button"
                    disabled={creating}
                    onClick={() =>
                      void dispatch(addChannelResources({ kind: "folders" }))
                    }
                  >
                    Folders
                  </button>
                </>
              ) : null}
            </div>
            {draft.resources.length > 0 ? (
              <ul className="new-project-resources">
                {draft.resources.map((path) => (
                  <li key={path} className="new-project-resource">
                    <DesktopIcon name="file" size={14} />
                    <span className="new-project-resource-name">{pathName(path)}</span>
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
            {flow.leftOut > 0 ? (
              <p className="new-project-hint" role="status">
                {flow.leftOut === 1 ? "One didn’t" : `${flow.leftOut} didn’t`} fit: a
                project holds up to {channelRules.maxResources} files and folders.
              </p>
            ) : null}
          </div>
          {flow.owners.length > 1 ? (
            <div className="new-project-field">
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
          {making.sources ? (
            <div className="new-project-field">
              <span className="new-project-label">Issues</span>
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
            </div>
          ) : null}
          {canChooseFolder ? (
            <div className="new-project-where">
              <DesktopIcon name="folder" size={14} />
              <span>
                Agents work in{" "}
                <b title={folder ?? undefined}>
                  {folder ? pathName(folder) : "a new folder"}
                </b>
              </span>
              <button
                type="button"
                className="new-project-text-button"
                disabled={creating}
                onClick={() => setChoosing(true)}
              >
                {folder ? "Change" : "Choose a folder"}
              </button>
              {folder ? (
                <button
                  type="button"
                  className="new-project-text-button"
                  disabled={creating}
                  onClick={() =>
                    dispatch(draftChannel({ change: { folder: undefined } }))
                  }
                >
                  Use a new folder
                </button>
              ) : null}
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

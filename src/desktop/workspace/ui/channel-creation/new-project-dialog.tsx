import { useRef, useState, type DragEvent, type KeyboardEvent } from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { Kbd } from "@nessa-ui/react/kbd"
import { isMac } from "../../../adapters/platform"
import { DesktopIcon } from "../../../ui/icons"
import type { ChannelCreation } from "../../application/workspace-state"
import {
  chooseChannelFolder,
  closeChannelCreation,
  createChannel,
  draftChannel,
} from "../../adapters/store/commands"
import { useWorkspaceDispatch } from "../../adapters/store/hooks"
import { failureText, pathName } from "../../model/channel-draft"
import "./new-project-dialog.css"

type Resource =
  | { readonly kind: "file"; readonly label: string; readonly meta: string }
  | { readonly kind: "folder"; readonly label: string; readonly meta: string }
  | { readonly kind: "repo"; readonly label: string; readonly meta: string }
  | { readonly kind: "link"; readonly label: string; readonly meta: string }

const createChord = isMac ? "⌘↩" : "Ctrl ↩"

function sizeOf(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1048576) return `${Math.round(bytes / 1024)} KB`
  return `${(bytes / 1048576).toFixed(1)} MB`
}

function linkOf(text: string): Resource | null {
  const trimmed = text.trim()
  if (!trimmed) return null
  const repo = trimmed.match(/github\.com\/([\w.-]+\/[\w.-]+)/)
  if (repo)
    return { kind: "repo", label: repo[1].replace(/\.git$/, ""), meta: "repository" }
  if (!/^https?:\/\//.test(trimmed) && !/^[\w-]+\.[\w.-]+/.test(trimmed)) return null
  return { kind: "link", label: trimmed.replace(/^https?:\/\//, ""), meta: "link" }
}

const resourceIcon = {
  file: "file",
  folder: "folder",
  repo: "branch",
  link: "site",
} as const

export default function NewProjectDialog({ flow }: { flow: ChannelCreation }) {
  const dispatch = useWorkspaceDispatch()
  const [name, setName] = useState(flow.draft.name)
  const [instructions, setInstructions] = useState(flow.draft.notes)
  const [resources, setResources] = useState<readonly Resource[]>([])
  const [link, setLink] = useState("")
  const [over, setOver] = useState(false)
  const nameField = useRef<HTMLInputElement>(null)
  const ready = name.trim().length > 0 && !flow.creating

  const add = (more: readonly Resource[]) =>
    setResources((now) => [
      ...now,
      ...more.filter((each) => !now.some((held) => held.label === each.label)),
    ])

  const create = () => {
    if (!ready) return
    const links = resources.filter((each) => each.kind === "link" || each.kind === "repo")
    const notes = [
      instructions.trim(),
      links.length ? `Links:\n${links.map((each) => `- ${each.label}`).join("\n")}` : "",
    ]
      .filter(Boolean)
      .join("\n\n")
    dispatch(draftChannel({ change: { name: name.trim(), notes, coordinator: true } }))
    void dispatch(createChannel())
  }

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "Enter" && (isMac ? event.metaKey : event.ctrlKey)) {
      event.preventDefault()
      create()
    }
  }

  const onDrop = (event: DragEvent) => {
    event.preventDefault()
    setOver(false)
    const files = [...event.dataTransfer.files].map((file): Resource =>
      file.type === "" && file.size % 4096 === 0
        ? { kind: "folder", label: file.name, meta: "folder" }
        : { kind: "file", label: file.name, meta: sizeOf(file.size) },
    )
    const dropped = linkOf(
      event.dataTransfer.getData("text/uri-list") ||
        event.dataTransfer.getData("text/plain"),
    )
    add(dropped ? [...files, dropped] : files)
  }

  const folder = flow.draft.folder
  return (
    <Dialog
      open
      size="md"
      title="New project"
      description="Every project gets a coordinator. Its threads open as tabs."
      className="new-project"
      onOpenChange={(open) => {
        if (!open && !flow.creating) dispatch(closeChannelCreation())
      }}
      onKeyDown={onKeyDown}
      onOpenAutoFocus={(event) => {
        event.preventDefault()
        nameField.current?.focus()
      }}
      footer={
        <div className="new-project-foot">
          <span className="new-project-failure" role="status">
            {flow.failure ? failureText(flow.failure) : null}
          </span>
          <Button
            variant="tinted"
            size="30"
            shape="pill"
            disabled={flow.creating}
            onClick={() => dispatch(closeChannelCreation())}
          >
            Cancel
          </Button>
          <Button
            variant="inverse"
            size="30"
            shape="pill"
            disabled={!ready}
            onClick={create}
          >
            {flow.creating ? "Creating…" : "Create project"}
            <Kbd className="new-project-kbd">{createChord}</Kbd>
          </Button>
        </div>
      }
    >
      <div className="new-project-body">
        <label className="new-project-field">
          <span className="new-project-label">Name</span>
          <input
            ref={nameField}
            className="new-project-input"
            placeholder="nessa-agent"
            value={name}
            maxLength={80}
            onChange={(event) => setName(event.target.value)}
            onKeyDown={(event) => {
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
            className="new-project-input new-project-notes"
            placeholder="What the coordinator should know about this project"
            value={instructions}
            rows={4}
            onChange={(event) => setInstructions(event.target.value)}
          />
        </label>
        <div className="new-project-field">
          <span className="new-project-label">
            Resources <span className="new-project-optional">optional</span>
          </span>
          <div
            className="new-project-drop"
            data-over={over || undefined}
            onDragOver={(event) => {
              event.preventDefault()
              setOver(true)
            }}
            onDragLeave={() => setOver(false)}
            onDrop={onDrop}
          >
            <DesktopIcon name="attach" size={15} />
            <input
              className="new-project-link"
              placeholder="Drop files, folders or links, or paste a link"
              value={link}
              onChange={(event) => setLink(event.target.value)}
              onKeyDown={(event) => {
                if (event.key !== "Enter") return
                event.preventDefault()
                const made = linkOf(link)
                if (made) {
                  add([made])
                  setLink("")
                }
              }}
              onPaste={(event) => {
                const made = linkOf(event.clipboardData.getData("text"))
                if (!made) return
                event.preventDefault()
                add([made])
              }}
            />
          </div>
          {resources.length > 0 ? (
            <ul className="new-project-resources">
              {resources.map((each) => (
                <li key={each.label} className="new-project-resource">
                  <DesktopIcon name={resourceIcon[each.kind]} size={14} />
                  <span className="new-project-resource-name">{each.label}</span>
                  <span className="new-project-resource-meta">{each.meta}</span>
                  <button
                    type="button"
                    aria-label={`Remove ${each.label}`}
                    onClick={() =>
                      setResources((now) =>
                        now.filter((held) => held.label !== each.label),
                      )
                    }
                  >
                    <DesktopIcon name="close" size={10} />
                  </button>
                </li>
              ))}
            </ul>
          ) : null}
        </div>
        <div className="new-project-where">
          <DesktopIcon name="folder" size={14} />
          <span>
            Agents work in <b>{folder ? pathName(folder) : "a new folder"}</b>
          </span>
          <button
            type="button"
            className="new-project-text-button"
            onClick={() => void dispatch(chooseChannelFolder())}
          >
            {folder ? "Change" : "Choose a folder"}
          </button>
        </div>
      </div>
    </Dialog>
  )
}

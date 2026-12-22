import { useState, type ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { Checkbox } from "@nessa-ui/react/checkbox"
import { Dialog } from "@nessa-ui/react/dialog"
import { Switch } from "@nessa-ui/react/switch"
import { ArtifactGlyph } from "../workspace/ui/artifacts/artifact-glyph"
import { showScene } from "./driver"
import { mockState, setMock, useMock, type PublishedItem } from "./model"
import { notesArtifactId, tripArtifactId } from "./sample-ids"
import "./publish.css"

export function ConfirmDialog({
  title,
  action,
  onConfirm,
  onClose,
  children,
}: {
  title: string
  action: string
  onConfirm: () => void
  onClose: () => void
  children: ReactNode
}) {
  return (
    <Dialog
      open
      size="md"
      title={title}
      className="pm-dialog"
      onOpenChange={(open) => {
        if (!open) onClose()
      }}
      footer={
        <>
          <Button variant="tinted" size="30" onClick={onClose}>
            Cancel
          </Button>
          <Button variant="danger" size="30" className="pm-delete" onClick={onConfirm}>
            {action}
          </Button>
        </>
      }
    >
      {children}
    </Dialog>
  )
}

const close = () => setMock({ deleting: null })

export function DeletePage({ item }: { item: PublishedItem }) {
  const [everywhere, setEverywhere] = useState(false)
  const here = useMock((state) =>
    item.id === "trip-planner"
      ? state.people.filter((each) => each.here && each.role !== "owner").length
      : 0,
  )
  const app = item.kind === "app"
  const confirm = () => {
    const state = mockState()
    setMock({
      deleting: null,
      page: null,
      libraryTab: "artifacts",
      published: state.published.filter((each) => each.id !== item.id),
      erased: everywhere ? [...state.erased, item.artifactId] : state.erased,
      ...(item.id === "trip-planner" && state.step === "live"
        ? { step: "new" as const }
        : {}),
    })
  }
  return (
    <ConfirmDialog
      title={`Delete ${item.name}?`}
      action="Delete"
      onConfirm={confirm}
      onClose={close}
    >
      <div className="pm-delete-what">
        <ArtifactGlyph kind={app ? "page" : "document"} />
        <span className="pm-row-text">
          <span className="pm-row-name">{item.name}</span>
          <small>{item.address}</small>
        </span>
        {here > 0 ? <small>{here} here now</small> : null}
      </div>
      <p className="pm-lead">
        The link stops working for everyone, and what people added on the page is deleted.
        This can’t be undone.
      </p>
      <label className="pm-row">
        <span className="pm-row-text">
          <span className="pm-row-name">Also delete it from my Library</span>
          <small>{everywhere ? "Nothing is left." : "Your own copy stays."}</small>
        </span>
        <Switch
          aria-label="Also delete it from my Library"
          checked={everywhere}
          onCheckedChange={setEverywhere}
        />
      </label>
    </ConfirmDialog>
  )
}

const chatArtifacts: readonly string[] = [tripArtifactId, notesArtifactId]

export function DeleteChat({ onClose }: { onClose: () => void }) {
  const [everything, setEverything] = useState(false)
  const confirm = () => {
    onClose()
    const { published, erased } = mockState()
    showScene("library-all", {
      chatGone: true,
      ...(everything
        ? {
            erased: [...erased, ...chatArtifacts],
            published: published.filter(
              (each) => !chatArtifacts.includes(each.artifactId),
            ),
          }
        : {}),
    })
  }
  return (
    <ConfirmDialog
      title="Delete this chat?"
      action="Delete"
      onConfirm={confirm}
      onClose={onClose}
    >
      <p className="pm-lead">
        It can’t be brought back. Trip planner and Lisbon notes{" "}
        {everything ? "are deleted too." : "stay in your Library."}
      </p>
      <label className="pm-check">
        <Checkbox
          checked={everything}
          onChange={(event) => setEverything(event.currentTarget.checked)}
        />
        <span className="pm-row-text">
          <span className="pm-row-name">Delete its artifacts too</span>
          {everything ? (
            <small>Both are published. Their links stop working.</small>
          ) : null}
        </span>
      </label>
    </ConfirmDialog>
  )
}

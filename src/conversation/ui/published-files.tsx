import { MAX_IMAGE_ATTACHMENT_BYTES } from "@nessa/client"
import { useId, useState } from "react"
import { ChevronDown, Download, File as FileIcon, Image as ImageIcon } from "lucide-react"
import { Button } from "@nessa-ui/react/button"
import { Card } from "@nessa-ui/react/card"
import { fileExtension, formatFileSize } from "@nessa-ui/react/file-preview"
import { previewableImage, type OpenedImage, type PublishedFile } from "../model"
import {
  HELD_FILE_NOT_SAVED_TEXT,
  heldFileFailureText,
  useHeldFile,
  useRetryHeldFile,
  useSaveHeldFile,
  type HeldFileSaving,
} from "./held-files"
import "./published-files.css"

/**
 * Whether a published file is shown as a picture in its card: a type this
 * window can paint (`previewableImage`), and no larger than an image the
 * gateway takes into a conversation. A bigger one is still saved whole; it is
 * not read just to be looked at.
 */
export function previewedInCard(file: PublishedFile): boolean {
  return previewableImage(file.mimeType) && file.size <= MAX_IMAGE_ATTACHMENT_BYTES
}

export function PublishedFiles({
  conversationId,
  files,
  onOpen,
}: {
  /** The gateway's identity for the conversation that holds them. */
  conversationId: string | undefined
  files: readonly PublishedFile[]
  onOpen?: (image: OpenedImage) => void
}) {
  if (files.length === 0) return null
  const entries = files.map((file, index) => ({
    file,
    key: `${file.digest}:${file.mimeType}:${index}`,
  }))
  const pictures = entries.filter(({ file }) => previewedInCard(file))
  const others = entries.filter(({ file }) => !previewedInCard(file))
  return (
    <ul
      aria-label={
        files.length === 1 ? "1 published file" : `${files.length} published files`
      }
      className="nessa-published-files m-0 flex list-none flex-col items-start gap-2 p-0"
      data-published-files
    >
      {pictures.map(({ file, key }) => (
        <li key={key} className="max-w-full">
          <PublishedFileCard
            conversationId={conversationId}
            file={file}
            onOpen={onOpen ? () => onOpen(openedImage(file)) : undefined}
          />
        </li>
      ))}
      {others.length > 0 ? (
        <li key="files" className="max-w-full">
          <PublishedFileGroup conversationId={conversationId} entries={others} />
        </li>
      ) : null}
    </ul>
  )
}

function PublishedFileGroup({
  conversationId,
  entries,
}: {
  conversationId: string | undefined
  entries: readonly { file: PublishedFile; key: string }[]
}) {
  const [open, setOpen] = useState(false)
  const rows = useId()
  const several = entries.length > 1
  const shown = open || !several
  const total = formatFileSize(entries.reduce((sum, { file }) => sum + file.size, 0))
  const kinds = [
    ...new Set(
      entries.map(({ file }) => fileExtension(file)?.toLowerCase().slice(0, 4) ?? "file"),
    ),
  ].slice(0, 3)
  return (
    <Card
      role="group"
      aria-label={
        several
          ? `${entries.length} files`
          : `${entries[0].file.name}, ${formatFileSize(entries[0].file.size)}`
      }
      className="nessa-file-group max-w-full gap-0 overflow-hidden py-0 shadow-none"
      data-published-file-group={several || undefined}
      data-open={shown || undefined}
    >
      {several ? (
        <button
          type="button"
          aria-expanded={open}
          aria-controls={rows}
          className="nessa-file-group-head flex cursor-default outline-none focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-ring items-center gap-2.5 border-0 bg-transparent py-1.5 ps-2 pe-3 text-left font-sans nessa-text-2 text-foreground hover:bg-accent"
          onClick={() => setOpen((was) => !was)}
        >
          <span className="nessa-file-kinds flex" aria-hidden="true">
            {kinds.map((kind) => (
              <span key={kind}>{kind}</span>
            ))}
          </span>
          <span>{entries.length} files</span>
          <span className="nessa-text-1 text-muted-foreground">{total}</span>
          <ChevronDown
            aria-hidden="true"
            className="nessa-file-group-chevron ms-auto size-3.5 text-muted-foreground"
          />
        </button>
      ) : null}
      <div id={rows} className="nessa-file-group-body" inert={!shown}>
        <ul
          className={`m-0 flex list-none flex-col p-0${several ? " border-t border-border" : ""}`}
        >
          {entries.map(({ file, key }) => (
            <li
              key={key}
              data-published-file={file.name}
              title={`${file.name}, ${formatFileSize(file.size)}`}
            >
              <PublishedFileRow conversationId={conversationId} file={file} />
            </li>
          ))}
        </ul>
      </div>
    </Card>
  )
}

function openedImage(file: PublishedFile): OpenedImage {
  return {
    kind: "held",
    name: file.name,
    fileName: file.name,
    image: { digest: file.digest, mimeType: file.mimeType, size: file.size },
  }
}

function PublishedFileCard({
  conversationId,
  file,
  onOpen,
}: {
  conversationId: string | undefined
  file: PublishedFile
  onOpen: (() => void) | undefined
}) {
  const previewed = previewedInCard(file)
  const size = formatFileSize(file.size)
  return (
    <Card
      role="group"
      aria-label={`${file.name}, ${size}`}
      className="w-(--nessa-file-card) max-w-full gap-0 overflow-hidden py-0 shadow-none"
      data-published-file={file.name}
      title={`${file.name}, ${size}`}
    >
      {previewed ? (
        <PublishedPicture conversationId={conversationId} file={file} onOpen={onOpen} />
      ) : null}
      <PublishedFileRow conversationId={conversationId} file={file} />
    </Card>
  )
}

function PublishedFileRow({
  conversationId,
  file,
}: {
  conversationId: string | undefined
  file: PublishedFile
}) {
  return (
    <div className="flex min-w-0 items-center gap-2 py-1.5 ps-3 pe-1.5">
      {previewableImage(file.mimeType) ? (
        <ImageIcon aria-hidden="true" className="size-4 shrink-0 text-muted-foreground" />
      ) : (
        <FileIcon aria-hidden="true" className="size-4 shrink-0 text-muted-foreground" />
      )}
      <span className="min-w-0 flex-1 truncate font-sans nessa-text-2">{file.name}</span>
      <span className="shrink-0 font-sans nessa-text-1 text-muted-foreground">
        {formatFileSize(file.size)}
      </span>
      <SaveButton conversationId={conversationId} file={file} />
    </div>
  )
}

const pictureArea = "flex h-48 w-full items-center justify-center bg-accent"

/** The picture itself, once verified; until then, and if it never is, a labelled stand-in. */
function PublishedPicture({
  conversationId,
  file,
  onOpen,
}: {
  conversationId: string | undefined
  file: PublishedFile
  onOpen: (() => void) | undefined
}) {
  const shown = useHeldFile(conversationId, file)
  const retry = useRetryHeldFile(conversationId, file)
  if (shown?.state === "shown") {
    const picture = (
      <img
        src={shown.url}
        alt={onOpen ? "" : file.name}
        draggable={false}
        className="max-h-full max-w-full object-contain"
      />
    )
    return onOpen ? (
      <button
        type="button"
        aria-label={`Open ${file.name}`}
        className={`${pictureArea} cursor-pointer border-0 p-0`}
        data-held-file="shown"
        onClick={onOpen}
      >
        {picture}
      </button>
    ) : (
      <span className={pictureArea} data-held-file="shown">
        {picture}
      </span>
    )
  }
  if (shown?.state === "failed")
    return (
      <span
        className={`${pictureArea} flex-col gap-1 px-3 text-center`}
        data-held-file="failed"
      >
        <span className="font-sans nessa-text-1 text-muted-foreground">
          {heldFileFailureText(shown.reason)}
        </span>
        {shown.reason === "unavailable" && retry ? (
          <Button type="button" variant="plain" size="sm" onClick={retry}>
            Retry
          </Button>
        ) : null}
      </span>
    )
  return (
    <span
      className={`${pictureArea} animate-pulse`}
      aria-busy={shown ? true : undefined}
      data-held-file={shown?.state ?? "unread"}
    />
  )
}

export function SaveButton({
  conversationId,
  file,
}: {
  conversationId: string | undefined
  file: PublishedFile
}) {
  const { saving, save } = useSaveHeldFile(conversationId, file, file.name)
  if (!save) return null
  return (
    <>
      <SavingNote saving={saving} />
      <Button
        type="button"
        variant="plain"
        size="icon-sm"
        aria-label={`Save ${file.name}`}
        title={`Save ${file.name}`}
        disabled={saving.state === "saving"}
        aria-busy={saving.state === "saving" || undefined}
        onClick={save}
      >
        <Download aria-hidden="true" />
      </Button>
    </>
  )
}

/**
 * Says when a save failed. The live region stays mounted, empty until then,
 * so a screen reader hears the words when they appear; empty, it gives back
 * the gap beside it.
 */
function SavingNote({ saving }: { saving: HeldFileSaving }) {
  return (
    <span
      role="status"
      className="shrink-0 font-sans nessa-text-1 text-destructive empty:-ms-2"
    >
      {saving.state === "failed" ? HELD_FILE_NOT_SAVED_TEXT : null}
    </span>
  )
}

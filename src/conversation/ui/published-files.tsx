import { MAX_IMAGE_ATTACHMENT_BYTES } from "@nessa/client/internal"
import { useId, useRef, useState, type ReactNode } from "react"
import {
  ChevronDown,
  Download,
  File as FileIcon,
  Image as ImageIcon,
  Play,
  SquarePlay,
} from "lucide-react"
import { Button } from "@nessa-ui/react/button"
import { useKeptState } from "@nessa-ui/react/lib/kept-state"
import { Card } from "@nessa-ui/react/card"
import { fileExtension, formatFileSize } from "@nessa-ui/react/file-preview"
import {
  isVideoFile,
  previewableImage,
  type OpenedImage,
  type PublishedFile,
} from "../model"
import {
  HELD_FILE_NOT_SAVED_TEXT,
  heldFileFailureText,
  useHeldFile,
  useRetryHeldFile,
  useSaveHeldFile,
  type HeldFileShown,
  type HeldFileSaving,
} from "./held-files"
import "./published-files.css"

const readUnasked = (file: PublishedFile) => file.size <= MAX_IMAGE_ATTACHMENT_BYTES

export function previewedInCard(file: PublishedFile): boolean {
  return (
    isVideoFile(file.mediaType) || (previewableImage(file.mediaType) && readUnasked(file))
  )
}

export function PublishedFiles({
  conversationId,
  files,
  onOpen,
}: {
  conversationId: string | undefined
  files: readonly PublishedFile[]
  onOpen?: (image: OpenedImage) => void
}) {
  if (files.length === 0) return null
  const entries = files.map((file, index) => ({
    file,
    key: `${file.digest}:${file.mediaType}:${index}`,
  }))
  const previewed = entries.filter(({ file }) => previewedInCard(file))
  const others = entries.filter(({ file }) => !previewedInCard(file))
  return (
    <ul
      aria-label={
        files.length === 1 ? "1 published file" : `${files.length} published files`
      }
      className="nessa-published-files m-0 flex list-none flex-col items-start gap-2 p-0"
      data-published-files
    >
      {previewed.map(({ file, key }) => (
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
        <ul className="m-0 flex list-none flex-col p-0">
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
    image: { digest: file.digest, mediaType: file.mediaType, size: file.size },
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
  const video = isVideoFile(file.mediaType)
  const size = formatFileSize(file.size)
  return (
    <Card
      role="group"
      aria-label={`${file.name}, ${size}`}
      className={`${video ? "w-(--nessa-video-card)" : "w-(--nessa-file-card)"} max-w-full gap-0 overflow-hidden py-0 shadow-none`}
      data-published-file={file.name}
      title={`${file.name}, ${size}`}
    >
      {video ? (
        <PublishedVideo conversationId={conversationId} file={file} />
      ) : (
        <PublishedPicture conversationId={conversationId} file={file} onOpen={onOpen} />
      )}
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
      {previewableImage(file.mediaType) ? (
        <ImageIcon aria-hidden="true" className="size-4 shrink-0 text-muted-foreground" />
      ) : isVideoFile(file.mediaType) ? (
        <SquarePlay
          aria-hidden="true"
          className="size-4 shrink-0 text-muted-foreground"
        />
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
  return <NotShown area={pictureArea} shown={shown} retry={retry} />
}

const videoArea = "flex aspect-video w-full items-center justify-center bg-accent"

function PublishedVideo({
  conversationId,
  file,
}: {
  conversationId: string | undefined
  file: PublishedFile
}) {
  const [asked, setAsked] = useKeptState(`video:${file.digest}`, readUnasked(file))
  const [playAtOnce, setPlayAtOnce] = useState(false)
  const player = useRef<HTMLDivElement>(null)
  const holdFocus = () => player.current?.focus({ preventScroll: true })
  return (
    <div ref={player} role="group" aria-label={`${file.name} player`} tabIndex={-1}>
      {asked ? (
        <VideoPlayer
          conversationId={conversationId}
          file={file}
          playAtOnce={playAtOnce}
          holdFocus={holdFocus}
        />
      ) : (
        <span className={videoArea} data-held-file="unasked">
          <Button
            type="button"
            variant="tinted"
            aria-label={`Play ${file.name}`}
            onClick={() => {
              holdFocus()
              player.current?.dispatchEvent(new Event("play"))
              setPlayAtOnce(true)
              setAsked(true)
            }}
          >
            <Play aria-hidden="true" />
            Play
          </Button>
        </span>
      )}
    </div>
  )
}

function VideoPlayer({
  conversationId,
  file,
  playAtOnce,
  holdFocus,
}: {
  conversationId: string | undefined
  file: PublishedFile
  playAtOnce: boolean
  holdFocus: () => void
}) {
  const shown = useHeldFile(conversationId, file)
  const retry = useRetryHeldFile(conversationId, file)
  const [unplayable, setUnplayable] = useState<string>()
  if (shown?.state !== "shown")
    return (
      <NotShown
        area={videoArea}
        shown={shown}
        retry={
          retry &&
          (() => {
            holdFocus()
            retry()
          })
        }
        waiting={readUnasked(file) ? undefined : "Loading video…"}
      />
    )
  if (unplayable === shown.url)
    return (
      <AreaNote area={videoArea} state="unplayable" text="This video can’t play here" />
    )
  return (
    <video
      src={shown.url}
      controls
      playsInline
      preload={playAtOnce ? "metadata" : "auto"}
      onLoadedMetadata={
        playAtOnce
          ? ({ currentTarget: video }) => void video.play().catch(() => {})
          : undefined
      }
      aria-label={file.name}
      className={`${videoArea} object-contain`}
      data-held-file="shown"
      onError={() => setUnplayable(shown.url)}
    />
  )
}

function NotShown({
  area,
  shown,
  retry,
  waiting,
}: {
  area: string
  shown: Exclude<HeldFileShown, { state: "shown" }> | undefined
  retry: (() => void) | undefined
  waiting?: string | undefined
}) {
  if (shown?.state === "failed")
    return (
      <AreaNote area={area} state="failed" text={heldFileFailureText(shown.reason)}>
        {shown.reason === "unavailable" && retry ? (
          <Button type="button" variant="plain" size="sm" onClick={retry}>
            Retry
          </Button>
        ) : null}
      </AreaNote>
    )
  return (
    <span
      className={`${area} ${waiting ? "" : "animate-pulse"} font-sans nessa-text-1 text-muted-foreground`}
      role={waiting ? "status" : undefined}
      aria-busy={shown ? true : undefined}
      data-held-file={shown?.state ?? "unread"}
    >
      {waiting}
    </span>
  )
}

function AreaNote({
  area,
  state,
  text,
  children,
}: {
  area: string
  state: "failed" | "unplayable"
  text: string
  children?: ReactNode
}) {
  return (
    <span className={`${area} flex-col gap-1 px-3 text-center`} data-held-file={state}>
      <span className="font-sans nessa-text-1 text-muted-foreground">{text}</span>
      {children}
    </span>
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

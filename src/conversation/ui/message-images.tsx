import type * as React from "react"
import { File as FileIcon, Image as ImageIcon, RotateCw } from "lucide-react"
import { Button } from "@nessa-ui/react/button"
import { ChatAttachmentTile } from "@nessa-ui/react/chat-bubbles"
import {
  imageReferenceLabel,
  isImageFile,
  isVideoFile,
  linkedFile,
  previewableImage,
  STORED_IMAGE_EXTENSION,
  type ImageReference,
  type MessageContent,
  type OpenedImage,
} from "../model"
import { PublishedFiles } from "./published-files"
import { heldFileFailureText, useHeldFile, useRetryHeldFile } from "./held-files"

const tile = "flex h-16 items-center justify-center overflow-hidden rounded-xl bg-accent"

export function MessageImages({
  content,
  conversationId,
  onOpen,
}: {
  content: Readonly<MessageContent>
  conversationId?: string
  onOpen?: (image: OpenedImage) => void
}) {
  type Tile = {
    key: string
    label: string
    title: string
    src: string | undefined
    file?: true
    held?: ImageReference
  }
  const tiles = content.flatMap((part, index): Tile[] => {
    if (part.type === "file" && isImageFile(part.resource.mimeType))
      return [
        {
          key: part.placementId,
          label: part.resource.name,
          title: part.resource.name,
          src: previewableImage(part.resource.mimeType)
            ? part.resource.previewUrl
            : undefined,
        },
      ]
    if (part.type === "file" && linkedFile(part.resource))
      return [
        {
          key: part.placementId,
          label: part.resource.name,
          title: part.resource.path ?? part.resource.name,
          src: undefined,
          file: true,
        },
      ]
    if (part.type === "image-reference")
      return [
        {
          key: `${part.digest}:${index}`,
          label: imageReferenceLabel(part.mediaType, part.size),
          title: imageReferenceLabel(part.mediaType, part.size),
          src: undefined,
          held: { digest: part.digest, mediaType: part.mediaType, size: part.size },
        },
      ]
    if (part.type === "uploaded-file-reference" && !isVideoFile(part.mediaType))
      return [
        {
          key: `${part.digest}:${index}`,
          label: part.name,
          title: part.name,
          src: undefined,
          file: true,
        },
      ]
    if (part.type === "file-reference")
      return [
        {
          key: `${part.path}:${index}`,
          label: part.path.slice(part.path.lastIndexOf("/") + 1),
          title: part.path,
          src: undefined,
          file: true,
        },
      ]
    return []
  })
  const videos = content.flatMap((part) =>
    part.type === "uploaded-file-reference" && isVideoFile(part.mediaType) ? [part] : [],
  )
  const films =
    videos.length > 0 ? (
      <div className="[&:not(:first-child)]:mt-2">
        <PublishedFiles conversationId={conversationId} files={videos} />
      </div>
    ) : null
  if (tiles.length === 0) return films
  return (
    <>
      <ul
        aria-label={tiles.length === 1 ? "1 attachment" : `${tiles.length} attachments`}
        className="nessa-message-images m-0 flex list-none flex-wrap gap-1.5 p-0 [&:not(:first-child)]:mt-2"
      >
        {tiles.map((item) => (
          <li key={item.key} title={item.title} className="inline-flex">
            {item.held ? (
              <HeldImageTile
                conversationId={conversationId}
                image={item.held}
                label={item.label}
                onOpen={onOpen}
              />
            ) : item.src ? (
              <ChatAttachmentTile label={item.label} imageSrc={item.src} />
            ) : (
              <Placeholder label={item.label} file={item.file} />
            )}
          </li>
        ))}
      </ul>
      {films}
    </>
  )
}

function HeldImageTile({
  conversationId,
  image,
  label,
  onOpen,
}: {
  conversationId: string | undefined
  image: ImageReference
  label: string
  onOpen: ((image: OpenedImage) => void) | undefined
}) {
  const shown = useHeldFile(conversationId, image)
  const retry = useRetryHeldFile(conversationId, image)
  if (shown?.state === "shown")
    return (
      <ChatAttachmentTile
        label={label}
        imageSrc={shown.url}
        onOpen={
          onOpen
            ? () =>
                onOpen({
                  kind: "held",
                  name: label,
                  fileName: `image.${STORED_IMAGE_EXTENSION[image.mediaType]}`,
                  image,
                })
            : undefined
        }
      />
    )
  if (shown?.state !== "failed") return <Placeholder label={label} />
  const reason = heldFileFailureText(shown.reason)
  return (
    <Placeholder label={reason} failed>
      {shown.reason === "unavailable" && retry ? (
        <Button
          type="button"
          variant="plain"
          size="22"
          shape="pill"
          aria-label={`${label}: ${reason}. Retry`}
          onClick={retry}
        >
          <RotateCw aria-hidden="true" />
          Retry
        </Button>
      ) : null}
    </Placeholder>
  )
}

function Placeholder({
  label,
  file,
  failed,
  children,
}: {
  label: string
  file?: true
  failed?: true
  children?: React.ReactNode
}) {
  return (
    <span
      className={`${tile} w-32 flex-col gap-1 px-1.5 text-accent-foreground`}
      data-image-reference
      data-held-file={failed ? "failed" : undefined}
    >
      {children ??
        (file ? (
          <FileIcon aria-hidden="true" className="size-5 text-muted-foreground" />
        ) : (
          <ImageIcon aria-hidden="true" className="size-5 text-muted-foreground" />
        ))}
      <span className="w-full truncate text-center font-sans nessa-text-1">{label}</span>
    </span>
  )
}

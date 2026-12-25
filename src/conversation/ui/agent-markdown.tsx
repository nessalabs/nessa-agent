import * as React from "react"
import { Globe, Image as ImageIcon } from "lucide-react"
import { Button } from "@nessa-ui/react/button"
import type { DocumentEditorProps } from "@nessa-ui/react/document-editor"
import type { FilePreviewRendererMap } from "@nessa-ui/react/file-preview/file-preview-context"
import { FilePreviewMarkdown } from "@nessa-ui/react/file-preview/file-preview-markdown"
import {
  MessageMarkdown,
  type MessageMarkdownProps,
} from "@nessa-ui/react/message-markdown"
import {
  ReplyMarkdown,
  type ReplyMarkdownComponents,
  type ReplyMarkdownProps,
} from "@nessa-ui/react/reply-markdown"

function webAddress(address: unknown): URL | undefined {
  if (typeof address !== "string" || !URL.canParse(address, document.baseURI))
    return undefined
  return new URL(address, document.baseURI)
}

function ownAddress(url: URL): boolean {
  return url.protocol === location.protocol && url.host === location.host
}

function MarkdownImage({ src, alt, title }: React.ComponentProps<"img">) {
  const [asked, setAsked] = React.useState<{
    readonly src: string
    readonly state: "loading" | "shown" | "failed"
  }>()
  const label = alt?.trim() ?? ""
  const url = webAddress(src)
  if (typeof src !== "string" || !url) return label ? <span>{label}</span> : null
  if (url.protocol === "data:" || ownAddress(url))
    return <img src={src} alt={label} title={title} />
  const state = asked?.src === src ? asked.state : undefined
  return (
    <>
      {state === "shown" ? null : (
        <Button
          type="button"
          variant="tinted"
          size="24"
          wrap
          data-remote-image=""
          className="my-0.5 max-w-full items-start rounded-md px-2 py-1 text-left align-middle focus-visible:[outline:var(--desktop-focus-outline,1.5px_solid_var(--ring))]! focus-visible:outline-offset-2!"
          title={url.href}
          aria-busy={state === "loading"}
          onClick={(event) => {
            event.preventDefault()
            event.stopPropagation()
            if (state !== "loading") setAsked({ src, state: "loading" })
          }}
        >
          <ImageIcon
            aria-hidden="true"
            className="nessa-text-2 mt-[calc((1lh-0.875rem)/2)]"
          />
          <span className="nessa-text-2 flex min-w-0 flex-wrap gap-x-1.5">
            <bdi className="max-w-full truncate">{label || "Image"}</bdi>
            <span className="text-muted-foreground">
              {state === "loading"
                ? `Loading from ${url.host}…`
                : state === "failed"
                  ? `Couldn’t load from ${url.host}. Try again`
                  : `Load from ${url.host}`}
            </span>
          </span>
        </Button>
      )}
      {state === "loading" || state === "shown" ? (
        <img
          src={src}
          alt={label}
          title={title}
          hidden={state === "loading"}
          referrerPolicy="no-referrer"
          onLoad={() => setAsked({ src, state: "shown" })}
          onError={() => setAsked({ src, state: "failed" })}
        />
      ) : null}
    </>
  )
}

function MarkdownLink({
  node: _node,
  children,
  ...rest
}: React.ComponentProps<"a"> & { node?: unknown }) {
  const url = webAddress(rest.href)
  return (
    <a {...rest}>
      {url && /^https?:$/.test(url.protocol) && !ownAddress(url) ? (
        <Globe
          aria-hidden="true"
          className="mr-[0.3em] inline size-[1em] align-[-0.125em] text-muted-foreground"
        />
      ) : null}
      {children}
    </a>
  )
}

export const agentMarkdownElements = { a: MarkdownLink, img: MarkdownImage }

export function AgentMarkdown({ components, ...props }: ReplyMarkdownProps) {
  const drawn = React.useMemo<ReplyMarkdownComponents>(
    () => ({ ...agentMarkdownElements, ...components }),
    [components],
  )
  return <ReplyMarkdown {...props} components={drawn} />
}

export function AgentMessageMarkdown({ components, ...props }: MessageMarkdownProps) {
  const drawn = React.useMemo(
    () => ({ ...agentMarkdownElements, ...components }),
    [components],
  )
  return <MessageMarkdown {...props} components={drawn} />
}

export const agentDocumentImage: NonNullable<DocumentEditorProps["renderImage"]> = ({
  src,
  alt,
}) => <MarkdownImage src={src} alt={alt} />

export const agentFileRenderers: FilePreviewRendererMap = {
  markdown: (props) => (
    <FilePreviewMarkdown {...props} components={agentMarkdownElements} />
  ),
}

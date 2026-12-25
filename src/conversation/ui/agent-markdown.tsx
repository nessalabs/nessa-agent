import * as React from "react"
import { Globe, Image as ImageIcon } from "lucide-react"
import { Button } from "@nessa-ui/react/button"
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
  if (ownAddress(url)) return <img src={src} alt={label} title={title} />
  const state = asked?.src === src ? asked.state : undefined
  return (
    <>
      {state === "shown" ? null : (
        <Button
          type="button"
          variant="tinted"
          size="24"
          shape="pill"
          wrap
          data-remote-image=""
          className="my-0.5 max-w-full text-left align-middle"
          title={url.href}
          aria-busy={state === "loading"}
          onClick={(event) => {
            event.preventDefault()
            event.stopPropagation()
            if (state !== "loading") setAsked({ src, state: "loading" })
          }}
        >
          <ImageIcon aria-hidden="true" />
          <span className="flex min-w-0 flex-wrap gap-x-1.5">
            <bdi className="max-w-full truncate">{label || "Image"}</bdi>
            <span className="break-all whitespace-normal text-muted-foreground">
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

export const offlineMarkdown = { a: MarkdownLink, img: MarkdownImage }

export function AgentMarkdown({ components, ...props }: ReplyMarkdownProps) {
  const drawn = React.useMemo<ReplyMarkdownComponents>(
    () => ({ ...offlineMarkdown, ...components }),
    [components],
  )
  return <ReplyMarkdown {...props} components={drawn} />
}

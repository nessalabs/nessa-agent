import { useEffect, useState } from "react"
import { useClipboardWrite } from "../../conversation"
import { IconButton } from "./icon-button"
import "./error-note.css"

export function ErrorNote({
  said,
  details,
  ...data
}: {
  said: string
  details: string
  [data: `data-${string}`]: string | undefined
}) {
  return (
    <span className="desktop-error-note" title={details} {...data}>
      <span className="desktop-error-note-said">{said}</span>
      <CopyErrorDetails className="desktop-error-note-copy" details={details} />
    </span>
  )
}

export function CopyErrorDetails({
  details,
  className,
}: {
  details: string
  className?: string
}) {
  const write = useClipboardWrite()
  const [copied, setCopied] = useState(false)
  useEffect(() => setCopied(false), [details])
  if (!write) return null
  return (
    <IconButton
      className={className}
      icon={copied ? "check" : "copy"}
      label={copied ? "Copied" : "Copy error details"}
      size="sm"
      tone="faint"
      onClick={() =>
        void write(details).then(
          () => setCopied(true),
          () => setCopied(false),
        )
      }
      data-error-copy=""
    />
  )
}

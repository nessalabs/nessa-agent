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
  const write = useClipboardWrite()
  const [copied, setCopied] = useState(false)
  useEffect(() => setCopied(false), [details])
  return (
    <span className="desktop-error-note" title={details} {...data}>
      <span className="desktop-error-note-said">{said}</span>
      {write ? (
        <IconButton
          className="desktop-error-note-copy"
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
      ) : null}
    </span>
  )
}

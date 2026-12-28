import { useEffect, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { useClipboardWrite } from "../../conversation"
import { IconButton } from "./icon-button"

function useCopied(details: string) {
  const write = useClipboardWrite()
  const [copied, setCopied] = useState(false)
  useEffect(() => setCopied(false), [details])
  if (!write) return null
  return {
    copied,
    copy: () =>
      void write(details).then(
        () => setCopied(true),
        () => setCopied(false),
      ),
  }
}

export function CopyDetailsButton({
  details,
  variant = "ghost",
}: {
  details: string
  variant?: "ghost" | "tinted"
}) {
  const clipboard = useCopied(details)
  if (!clipboard) return null
  return (
    <Button variant={variant} size="sm" onClick={clipboard.copy} data-error-copy="">
      <span aria-live="polite">{clipboard.copied ? "Copied" : "Copy details"}</span>
    </Button>
  )
}

export function CopyErrorDetails({
  details,
  label = "Copy error details",
  className,
}: {
  details: string
  label?: string
  className?: string
}) {
  const clipboard = useCopied(details)
  if (!clipboard) return null
  const { copied, copy } = clipboard
  return (
    <IconButton
      className={className}
      icon={copied ? "check" : "copy"}
      label={copied ? "Copied" : label}
      size="sm"
      tone="faint"
      onClick={copy}
      data-error-copy=""
    />
  )
}

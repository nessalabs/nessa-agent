import { createContext, useContext, useState, type ReactNode } from "react"
import { Check, Copy, X } from "lucide-react"
import { Button } from "@nessa-ui/react/button"

const Clipboard = createContext<((text: string) => Promise<void>) | null>(null)

/** The host supplies clipboard access; an unavailable or failed write is not success. */
export function ClipboardProvider({
  write,
  children,
}: {
  write: (text: string) => Promise<void>
  children: ReactNode
}) {
  return <Clipboard.Provider value={write}>{children}</Clipboard.Provider>
}

/** The host's clipboard writer, or null where it supplies none. */
export function useClipboardWrite(): ((text: string) => Promise<void>) | null {
  return useContext(Clipboard)
}

export function SendFailure({
  heading = "Error sending",
  details,
  code,
  summary,
  onRetry,
  onDiscard,
  pending = false,
}: {
  heading?: string
  details: string
  code?: string
  /** A few plain words of why; the details stay behind Copy. */
  summary?: string
  onRetry?: () => void
  onDiscard?: () => void
  pending?: boolean
}) {
  const write = useContext(Clipboard)
  const [copied, setCopied] = useState<string | null>(null)
  const [copyFailed, setCopyFailed] = useState(false)
  const diagnostic = code ? `${code}\n${details}` : details
  const copyLabel = copyFailed ? "Copy failed; try again" : "Copy error details"
  return (
    <div
      role="status"
      className="group mb-2 flex min-w-0 flex-wrap items-center gap-x-3 gap-y-2 rounded-xl bg-popover/90 py-2.5 ps-3.5 pe-2.5 font-sans text-popover-foreground shadow-sm ring-1 ring-border/50 ring-inset animate-in fade-in-0 slide-in-from-bottom-1 motion-reduce:animate-none"
      data-send-failure
    >
      <span className="flex min-w-0 flex-[999_1_8rem] flex-col gap-0.5">
        <span className="flex items-center gap-1 nessa-text-1 text-muted-foreground">
          {heading}
          {write ? (
            <Button
              variant="plain"
              size="icon-sm"
              className={
                copyFailed
                  ? "-my-1 size-6"
                  : "-my-1 size-6 opacity-0 transition-opacity group-focus-within:opacity-100 group-hover:opacity-100"
              }
              aria-label={copyLabel}
              title={copyLabel}
              onClick={async () => {
                try {
                  await write(diagnostic)
                  setCopied(diagnostic)
                  setCopyFailed(false)
                } catch {
                  setCopyFailed(true)
                }
              }}
            >
              {copied === diagnostic && !copyFailed ? <Check /> : <Copy />}
            </Button>
          ) : null}
        </span>
        {summary || code ? (
          <span className="nessa-text-2 [overflow-wrap:anywhere]">{summary ?? code}</span>
        ) : null}
      </span>
      {onRetry || onDiscard ? (
        <span className="flex flex-[1_1_auto] items-center justify-end gap-1">
          {onRetry ? (
            <Button
              variant="inverse"
              size="30"
              shape="pill"
              className="flex-1"
              disabled={pending}
              onClick={onRetry}
            >
              Send again
            </Button>
          ) : null}
          {onDiscard ? (
            <Button
              variant="plain"
              size="icon-sm"
              aria-label="Discard"
              title="Discard"
              onClick={onDiscard}
            >
              <X />
            </Button>
          ) : null}
        </span>
      ) : null}
    </div>
  )
}

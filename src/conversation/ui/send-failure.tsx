import { createContext, useContext, useState, type ReactNode } from "react"
import { Check, Copy, X } from "lucide-react"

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
  const icon =
    "inline-flex shrink-0 cursor-pointer items-center justify-center rounded-full border-0 bg-transparent text-muted-foreground transition-[color,background-color,opacity] hover:bg-accent/60 hover:text-foreground focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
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
            <button
              type="button"
              className={`${icon} size-5 ${copyFailed ? "" : "opacity-0 group-focus-within:opacity-100 group-hover:opacity-100"}`}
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
              {copied === diagnostic && !copyFailed ? (
                <Check size={12} />
              ) : (
                <Copy size={12} />
              )}
            </button>
          ) : null}
        </span>
        {summary || code ? (
          <span className="nessa-text-2 [overflow-wrap:anywhere]">{summary ?? code}</span>
        ) : null}
      </span>
      {onRetry || onDiscard ? (
        <span className="flex flex-[1_1_auto] items-center justify-end gap-1">
          {onRetry ? (
            <button
              type="button"
              className="inline-flex min-h-7 flex-1 shrink-0 cursor-pointer items-center justify-center rounded-full border-0 bg-accent px-3 font-sans nessa-text-2 font-semibold whitespace-nowrap text-(--nessa-chat-accent-ink) transition-colors hover:bg-accent/70 disabled:cursor-default disabled:opacity-50 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
              disabled={pending}
              onClick={onRetry}
            >
              Send again
            </button>
          ) : null}
          {onDiscard ? (
            <button
              type="button"
              className={`${icon} size-7`}
              aria-label="Discard"
              title="Discard"
              onClick={onDiscard}
            >
              <X size={14} />
            </button>
          ) : null}
        </span>
      ) : null}
    </div>
  )
}

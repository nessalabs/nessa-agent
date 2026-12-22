import { useId, type ReactNode } from "react"
import { useKeptState } from "@nessa-ui/react/lib/kept-state"
import { useNow } from "../../../../clock"
import { retryCaptionText, type RetryCaption } from "../../model/retry"

/**
 * The quiet line above the person's message: who sent it when it was not the
 * person, and where the gateway's retries of it stand. Anything else said
 * about a message goes here too, as one more entry, so the bubble itself
 * never grows a row per fact. Entries read left to right, joined by a dot.
 */
export function MessageCaption({
  entries,
  details,
}: {
  entries: readonly CaptionEntry[]
  /** Drawn under the line, as wide as it, when an entry opened it. */
  details?: ReactNode
}) {
  if (entries.length === 0) return null
  return (
    <>
      <p className="workspace-message-caption">
        {entries.map((entry, index) => (
          <span
            key={entry.key}
            className="workspace-message-caption-entry"
            {...entry.data}
          >
            {index > 0 ? <span aria-hidden="true">·</span> : null}
            <span>{entry.node}</span>
          </span>
        ))}
      </p>
      {details}
    </>
  )
}

/** One entry on the caption line. `data` are its `data-*` attributes. */
export interface CaptionEntry {
  readonly key: string
  readonly node: ReactNode
  readonly data?: Readonly<Record<`data-${string}`, string>>
}

export function CaptionDisclosure({
  open,
  controls,
  onToggle,
  children,
}: {
  open: boolean
  controls: string
  onToggle: () => void
  children: ReactNode
}) {
  return (
    <button
      type="button"
      className="workspace-message-caption-button"
      aria-expanded={open}
      aria-controls={controls}
      onClick={onToggle}
    >
      {children}
      <svg
        className="workspace-message-caption-chevron"
        viewBox="0 0 10 10"
        aria-hidden="true"
      >
        <path d="M3.5 2 6.5 5 3.5 8" />
      </svg>
    </button>
  )
}

/**
 * The retry entry and what it opens: where the retries stand, and, pressed,
 * each different reason a try failed. The count says what it says now; a
 * wait counts down on this window's clock.
 */
export function useRetryEntry(retry: RetryCaption | undefined): {
  entry?: CaptionEntry
  details?: ReactNode
} {
  const [open, setOpen] = useKeptState("retry:open", false)
  const id = useId()
  if (!retry) return {}
  const text = <RetryText retry={retry} />
  const canOpen = retry.errors.length > 0
  return {
    entry: {
      key: "retry",
      data: { "data-retry": retry.phase },
      node: canOpen ? (
        <CaptionDisclosure
          open={open}
          controls={id}
          onToggle={() => setOpen((was) => !was)}
        >
          {text}
        </CaptionDisclosure>
      ) : (
        <span>{text}</span>
      ),
    },
    details:
      canOpen && open ? (
        <ul id={id} className="workspace-message-retry-errors" data-retry-errors="">
          {retry.errors.map((error) => (
            <li key={error}>{error}</li>
          ))}
        </ul>
      ) : null,
  }
}

/** Where the retries stand. A wait counts down each second on this window's clock. */
function RetryText({ retry }: { retry: RetryCaption }) {
  return retry.phase === "waiting" && retry.atMs !== undefined ? (
    <Countdown retry={retry} />
  ) : (
    <>{retryCaptionText(retry, 0)}</>
  )
}

function Countdown({ retry }: { retry: RetryCaption }) {
  const now = useNow(1000)
  return <>{retryCaptionText(retry, now)}</>
}

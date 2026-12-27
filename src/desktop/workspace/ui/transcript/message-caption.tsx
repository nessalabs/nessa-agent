import { useId, type ReactNode } from "react"
import { useKeptState } from "@nessa-ui/react/lib/kept-state"
import { useNow } from "../../../../clock"
import { retryCaptionText, type RetryCaption } from "../../model/retry"

export function MessageCaption({
  entries,
  details,
}: {
  entries: readonly CaptionEntry[]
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

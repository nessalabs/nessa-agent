/**
 * The Issues layout's small marks: a status ring, a priority's bars, the
 * GitHub mark, and the ring with a "!" that heads what waits on the person.
 * Each is decorative; the words beside it carry the meaning.
 */
import type { IssuePriority } from "@nessa/client"

export function StatusRing({ status }: { status: string }) {
  return <span className="issues-column-ring" data-status={status} aria-hidden="true" />
}

const priorityBars: Record<string, number> = { low: 1, medium: 2, high: 3, urgent: 3 }

export const priorityLabels: Record<IssuePriority, string> = {
  none: "No priority",
  low: "Low",
  medium: "Medium",
  high: "High",
  urgent: "Urgent",
}

/** Three rising bars, as many filled as the priority is high; urgent is a filled square with "!". */
export function PriorityMark({ priority }: { priority: IssuePriority }) {
  if (priority === "urgent")
    return (
      <svg
        className="issue-priority-mark"
        data-priority={priority}
        viewBox="0 0 16 16"
        width="14"
        height="14"
        aria-hidden="true"
      >
        <rect x="1.5" y="1.5" width="13" height="13" rx="3" fill="currentColor" />
        <path
          d="M8 4.5v4.5M8 11.2v.3"
          stroke="var(--background)"
          strokeWidth="1.8"
          strokeLinecap="round"
        />
      </svg>
    )
  const filled = priorityBars[priority] ?? 0
  return (
    <svg
      className="issue-priority-mark"
      data-priority={priority}
      viewBox="0 0 16 16"
      width="14"
      height="14"
      aria-hidden="true"
    >
      {[0, 1, 2].map((bar) => (
        <rect
          key={bar}
          x={2 + bar * 4.5}
          y={10 - bar * 3.5}
          width="3"
          height={4 + bar * 3.5}
          rx="1"
          fill="currentColor"
          opacity={bar < filled ? 1 : 0.28}
        />
      ))}
    </svg>
  )
}

export function GithubMark() {
  return (
    <svg
      className="issue-github-mark"
      viewBox="0 0 16 16"
      width="14"
      height="14"
      fill="currentColor"
      aria-hidden="true"
    >
      <path d="M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82.64-.18 1.32-.27 2-.27.68 0 1.36.09 2 .27 1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.013 8.013 0 0016 8c0-4.42-3.58-8-8-8z" />
    </svg>
  )
}

/** A ring with "!", in the accent: what waits on the person. */
export function NeedsYouMark() {
  return (
    <svg
      className="issue-needs-you-mark"
      viewBox="0 0 16 16"
      width="14"
      height="14"
      fill="none"
      aria-hidden="true"
    >
      <circle cx="8" cy="8" r="6.25" stroke="currentColor" strokeWidth="1.4" />
      <path
        d="M8 4.8v3.8M8 10.9v.2"
        stroke="currentColor"
        strokeWidth="1.6"
        strokeLinecap="round"
      />
    </svg>
  )
}

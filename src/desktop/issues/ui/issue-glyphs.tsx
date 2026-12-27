import type { IssuePriority } from "@nessa/client/internal"

function Ring({ color, dashed }: { color: string; dashed?: boolean }) {
  return (
    <circle
      cx="8"
      cy="8"
      r="5.6"
      fill="none"
      stroke={color}
      strokeWidth="1.3"
      strokeDasharray={dashed ? "2.2 2.2" : undefined}
    />
  )
}

function StatusMark({ status }: { status: string }) {
  switch (status) {
    case "backlog":
      return <Ring color="var(--desktop-faint)" dashed />
    case "working":
      return (
        <>
          <Ring color="color-mix(in oklab, var(--issues-working) 35%, transparent)" />
          <path
            d="M8 2.4a5.6 5.6 0 0 1 5.6 5.6"
            fill="none"
            stroke="var(--issues-working)"
            strokeWidth="1.3"
            strokeLinecap="round"
          />
          <circle cx="8" cy="8" r="1.7" fill="var(--issues-working)" />
        </>
      )
    case "review":
      return (
        <>
          <Ring color="var(--issues-review)" />
          <circle
            cx="8"
            cy="8"
            r="2.6"
            fill="none"
            stroke="var(--issues-review)"
            strokeWidth="1.3"
          />
        </>
      )
    case "done":
      return (
        <>
          <circle cx="8" cy="8" r="6.2" fill="var(--issues-done)" />
          <path
            d="m5.3 8.2 1.8 1.8 3.6-3.9"
            fill="none"
            stroke="var(--background)"
            strokeWidth="1.5"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </>
      )
    case "canceled":
      return (
        <>
          <Ring color="var(--desktop-faint)" />
          <path
            d="m5.8 10.2 4.4-4.4"
            stroke="var(--desktop-faint)"
            strokeWidth="1.3"
            strokeLinecap="round"
          />
        </>
      )
    default:
      return <Ring color="var(--issues-todo)" />
  }
}

export function StatusRing({ status }: { status: string }) {
  return (
    <svg
      className="issues-column-ring"
      data-status={status}
      viewBox="0 0 16 16"
      width="16"
      height="16"
      aria-hidden="true"
    >
      <StatusMark status={status} />
    </svg>
  )
}

const priorityBars: Record<string, number> = { low: 1, medium: 2, high: 3, urgent: 3 }

export const priorityLabels: Record<IssuePriority, string> = {
  none: "No priority",
  low: "Low",
  medium: "Medium",
  high: "High",
  urgent: "Urgent",
}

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

export type PlaceGlyphName =
  "issues" | "needsYou" | "handoffs" | "library" | "project" | "app"

export function PlaceGlyph({ name }: { name: PlaceGlyphName }) {
  const common = {
    className: "issues-place-glyph",
    fill: "none",
    stroke: "currentColor",
    "aria-hidden": true,
  } as const
  if (name === "needsYou")
    return (
      <svg {...common} viewBox="0 0 16 16" strokeWidth="1.3">
        <path d="M8 2.5v4M8 6.5 4 10.5M8 6.5l4 4" />
        <circle cx="4" cy="12" r="1.5" />
        <circle cx="12" cy="12" r="1.5" />
      </svg>
    )
  if (name === "handoffs")
    return (
      <svg
        {...common}
        viewBox="0 0 16 16"
        strokeWidth="1.3"
        strokeLinecap="round"
        strokeLinejoin="round"
      >
        <path d="M9.8 3.4 13.3 7l-3.5 3.5M13.3 7H6.6A3.9 3.9 0 0 0 2.7 10.9v1.7" />
      </svg>
    )
  if (name === "library")
    return (
      <svg {...common} viewBox="0 0 16 16" strokeWidth="1.3" strokeLinecap="round">
        <path d="M3 3v10M6.3 3v10M9.4 3.3l3 9.7" />
      </svg>
    )
  if (name === "app")
    return (
      <svg {...common} viewBox="0 0 16 16" strokeWidth="1.3">
        <rect x="2.5" y="2.5" width="4.6" height="4.6" rx="1.3" />
        <rect x="2.5" y="8.9" width="4.6" height="4.6" rx="1.3" />
        <rect x="8.9" y="8.9" width="4.6" height="4.6" rx="1.3" />
        <circle cx="11.2" cy="4.8" r="2.3" />
      </svg>
    )
  if (name === "project")
    return (
      <svg {...common} viewBox="0 0 16 16" strokeWidth="1.3">
        <path d="M2.5 5.2c0-.9.7-1.6 1.6-1.6h2.3l1.4 1.5h4.1c.9 0 1.6.7 1.6 1.6v4.9c0 .9-.7 1.6-1.6 1.6H4.1c-.9 0-1.6-.7-1.6-1.6Z" />
      </svg>
    )
  return (
    <svg {...common} viewBox="0 0 16 16" strokeWidth="1.3">
      <rect x="2.5" y="2.5" width="11" height="11" rx="3" />
      <path d="M5.5 6h5M5.5 8.5h5M5.5 11h3" />
    </svg>
  )
}

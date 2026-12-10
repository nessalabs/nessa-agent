import "./working.css"

export function Working({ label }: { label?: string }) {
  return (
    <span
      className="desktop-working"
      role="status"
      aria-label={label ? undefined : "Working"}
      data-labelled={label ? "" : undefined}
    >
      <svg viewBox="0 0 20 20" width="16" height="16" fill="none" aria-hidden="true">
        <g stroke="currentColor" strokeWidth="1.4" strokeLinecap="round">
          <circle cx="10" cy="10" r="6.25" opacity="0.25" />
          <path d="M16.25 10A6.25 6.25 0 0 0 10 3.75" />
        </g>
      </svg>
      {label}
    </span>
  )
}

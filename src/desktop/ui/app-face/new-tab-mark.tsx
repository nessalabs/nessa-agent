import { useId, type CSSProperties } from "react"

export function NewTabMark({ size = 16, style }: { size?: number; style?: CSSProperties }) {
  const shade = useId()
  return (
    <svg
      className="new-tab-mark"
      viewBox="0 0 24 24"
      width={size}
      height={size}
      aria-hidden="true"
      style={style}
    >
      <defs>
        <radialGradient id={shade} cx="0.36" cy="0.3" r="0.8">
          <stop offset="0" stopColor="currentColor" stopOpacity="1" />
          <stop offset="1" stopColor="currentColor" stopOpacity="0.72" />
        </radialGradient>
      </defs>
      <circle cx="12" cy="12" r="9" fill="var(--new-tab-mark-ground)" />
      <circle cx="12" cy="12" r="9" fill={`url(#${shade})`} />
    </svg>
  )
}

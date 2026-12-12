export function LibraryGlyph({ size = 14 }: { size?: number }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      aria-hidden="true"
      className="library-glyph"
    >
      <path d="M4 4v16M9 4v16" />
      <path d="M14 4.5l4.5 15" />
    </svg>
  )
}

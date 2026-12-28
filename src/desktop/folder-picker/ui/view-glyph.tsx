import type { FolderLayout } from "./folder-rows"

const strokes: Readonly<Record<FolderLayout, string>> = {
  icons: "M2.7 2.7h4v4h-4zM9.3 2.7h4v4h-4zM2.7 9.3h4v4h-4zM9.3 9.3h4v4h-4z",
  list: "M5.6 4h8M5.6 8h8M5.6 12h8M2.4 4h.01M2.4 8h.01M2.4 12h.01",
  columns: "M2.2 3h11.6v10H2.2zM6.1 3v10M9.9 3v10",
}

export function ViewGlyph({ layout }: { layout: FolderLayout }) {
  return (
    <svg
      width="16"
      height="16"
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.3"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d={strokes[layout]} />
    </svg>
  )
}

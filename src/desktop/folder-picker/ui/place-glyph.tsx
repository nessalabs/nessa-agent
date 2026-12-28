import type { FolderPlaceKind } from "../application/ports"

const strokes: Readonly<Record<FolderPlaceKind, string>> = {
  home: "M2.8 8.8 10 2.9l7.2 5.9M4.7 7.4v8.1c0 .8.5 1.3 1.3 1.3h8c.8 0 1.3-.5 1.3-1.3V7.4M8 16.8v-4.3c0-.5.3-.8.8-.8h2.4c.5 0 .8.3.8.8v4.3",
  desktop:
    "M4.2 3.7h11.6c1.1 0 1.7.6 1.7 1.7v9.2c0 1.1-.6 1.7-1.7 1.7H4.2c-1.1 0-1.7-.6-1.7-1.7V5.4c0-1.1.6-1.7 1.7-1.7ZM5.7 13.2h8.6",
  documents:
    "M6 2.5h5.3l4.2 4.2v9.1c0 1.1-.6 1.7-1.7 1.7H6.2c-1.1 0-1.7-.6-1.7-1.7V4.2c0-1.1.6-1.7 1.7-1.7ZM11.3 2.5v3.2c0 .7.3 1 1 1h3.2",
  downloads:
    "M10 2.5a7.5 7.5 0 1 1 0 15 7.5 7.5 0 0 1 0-15ZM10 6.3v7M7.2 10.7l2.8 2.8 2.8-2.8",
}

export function PlaceGlyph({ kind }: { kind: FolderPlaceKind }) {
  return (
    <svg
      width="18"
      height="18"
      viewBox="0 0 20 20"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.4"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d={strokes[kind]} />
    </svg>
  )
}

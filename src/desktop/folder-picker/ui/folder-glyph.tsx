import { useId } from "react"

export function FolderGlyph({ size = 16 }: { size?: number }) {
  const front = `${useId()}front`
  return (
    <svg
      className="folder-glyph"
      width={size}
      height={size}
      viewBox="0 0 32 32"
      aria-hidden="true"
    >
      <defs>
        <linearGradient id={front} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" className="folder-glyph-top" />
          <stop offset="1" className="folder-glyph-bottom" />
        </linearGradient>
      </defs>
      <path
        d="M1.5 7.9c0-1.9 1.1-3 3-3h5.7c.9 0 1.6.2 2.3.8l1.2 1c.6.5 1.1.7 1.9.7h11.9c1.9 0 3 1.1 3 3V15h-29Z"
        className="folder-glyph-back"
      />
      <rect
        x="2.7"
        y="9.3"
        width="26.6"
        height="5"
        rx="1.2"
        className="folder-glyph-paper"
      />
      <path
        d="M1.5 12.3c0-1.1.7-1.8 1.8-1.8h25.4c1.1 0 1.8.7 1.8 1.8v12c0 1.9-1.1 3-3 3h-23c-1.9 0-3-1.1-3-3Z"
        fill={`url(#${front})`}
      />
    </svg>
  )
}

function FileGlyph({ size }: { size: number }) {
  return (
    <svg
      className="file-glyph"
      width={size}
      height={size}
      viewBox="0 0 32 32"
      aria-hidden="true"
    >
      <path
        d="M6 5.5C6 3.6 7.1 2.5 9 2.5h9.5L26 10v16.5c0 1.9-1.1 3-3 3H9c-1.9 0-3-1.1-3-3Z"
        className="file-glyph-page"
      />
      <path d="M18.5 2.5 26 10h-5.5c-1.3 0-2-.7-2-2Z" className="file-glyph-corner" />
    </svg>
  )
}

export function EntryGlyph({ folder, size = 16 }: { folder: boolean; size?: number }) {
  return folder ? <FolderGlyph size={size} /> : <FileGlyph size={size} />
}

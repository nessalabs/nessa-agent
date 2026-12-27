import { DesktopIcon } from "../../ui/icons"

export function FolderGlyph({ size = 16 }: { size?: number }) {
  return (
    <svg
      className="folder-glyph"
      width={size}
      height={size}
      viewBox="0 0 32 32"
      aria-hidden="true"
    >
      <path
        d="M3 8.5A3.5 3.5 0 0 1 6.5 5h5.2c.9 0 1.8.36 2.4 1l1.6 1.5h9.8A3.5 3.5 0 0 1 29 11v3H3z"
        className="folder-glyph-back"
      />
      <path
        d="M3 12.5h26v11a3.5 3.5 0 0 1-3.5 3.5h-19A3.5 3.5 0 0 1 3 23.5z"
        className="folder-glyph-front"
      />
    </svg>
  )
}

export function EntryGlyph({ folder, size = 16 }: { folder: boolean; size?: number }) {
  return folder ? (
    <FolderGlyph size={size} />
  ) : (
    <DesktopIcon name="file" size={size === 16 ? 16 : size - 12} />
  )
}

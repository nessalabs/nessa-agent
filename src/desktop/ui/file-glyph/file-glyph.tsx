import { useId, type CSSProperties, type ReactNode } from "react"
import type { LibraryKind } from "../../workspace/model/artifact-library"
import type { ArtifactKind } from "../../workspace/model/artifacts"
import "./file-glyph.css"

export type FileKind = LibraryKind | ArtifactKind

const sheet =
  "M5.1 1.5h7.4q.9 0 1.5.6l2.9 2.9q.6.6.6 1.5v9.4a2.6 2.6 0 0 1-2.6 2.6h-9.8a2.6 2.6 0 0 1-2.6-2.6v-11.8a2.6 2.6 0 0 1 2.6-2.6Z"
const fold = "M12.8 1.52q.65.1 1.1.58l2.9 2.9q.5.5.58 1.2h-2.58a1.8 1.8 0 0 1-1.8-1.8Z"

const line = (d: string, w = 1.5) => (
  <path
    d={d}
    fill="none"
    stroke="currentColor"
    strokeWidth={w}
    strokeLinecap="round"
    strokeLinejoin="round"
  />
)
const solid = (d: string) => <path d={d} fill="currentColor" />

export const fileKinds: Readonly<
  Record<FileKind, { hue: number; chroma: number; lift?: number; ink: ReactNode }>
> = {
  document: {
    hue: 256,
    chroma: 0.15,
    ink: line("M6.9 9.6h6.2M6.9 12.3h6.2M6.9 15h3.4", 1.4),
  },
  page: {
    hue: 292,
    chroma: 0.15,
    ink: (
      <>
        <rect
          x="6.2"
          y="9"
          width="7.6"
          height="6.4"
          rx="1.5"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.3"
        />
        <path d="M6.4 11.2h7.2" stroke="currentColor" strokeWidth="1.3" />
      </>
    ),
  },
  dashboard: {
    hue: 70,
    chroma: 0.14,
    lift: 0.04,
    ink: line("M7.2 15.2v-2.4M10 15.2V9.4M12.8 15.2v-4", 1.8),
  },
  investigation: {
    hue: 190,
    chroma: 0.12,
    ink: line("M9.3 14a2.6 2.6 0 1 0 0-5.2 2.6 2.6 0 0 0 0 5.2ZM11.3 13.4l2 2", 1.6),
  },
  text: { hue: 260, chroma: 0.02, ink: line("M7.2 9.5h5.6M10 9.5v5.7", 1.6) },
  word: {
    hue: 262,
    chroma: 0.17,
    ink: line("M6.4 9.8l1.7 5.2L10 10.9l1.9 4.1 1.7-5.2", 1.5),
  },
  spreadsheet: {
    hue: 152,
    chroma: 0.13,
    ink: solid(
      "M6.9 9h2.4v2.6H6.3V9.6c0-.33.27-.6.6-.6ZM10.7 9h2.4c.33 0 .6.27.6.6v2h-3ZM6.3 12.9h3v2.6H6.9a.6.6 0 0 1-.6-.6ZM10.7 12.9h3v2a.6.6 0 0 1-.6.6h-2.4Z",
    ),
  },
  slides: {
    hue: 48,
    chroma: 0.16,
    ink: (
      <>
        {solid(
          "M6.9 8.7h6.2c.4 0 .7.3.7.7v3.4c0 .4-.3.7-.7.7H6.9a.7.7 0 0 1-.7-.7V9.4c0-.4.3-.7.7-.7Z",
        )}
        {line("M8.4 15.35h3.2", 1.3)}
      </>
    ),
  },
  pdf: {
    hue: 25,
    chroma: 0.19,
    ink: line("M7.9 15.4V9.4h2.5a1.9 1.9 0 0 1 0 3.8H7.9", 1.6),
  },
  image: {
    hue: 350,
    chroma: 0.16,
    ink: (
      <path
        fill="currentColor"
        fillRule="evenodd"
        d="M7.6 8.9h4.8a1.5 1.5 0 0 1 1.5 1.5v3.9a1.5 1.5 0 0 1-1.5 1.5H7.6a1.5 1.5 0 0 1-1.5-1.5v-3.9a1.5 1.5 0 0 1 1.5-1.5ZM8.5 10.2a.95.95 0 1 0 0 1.9.95.95 0 0 0 0-1.9ZM7.3 14.7h5.4v-1.2L11.3 11.9 9.2 14.1 8.4 13.4 7.3 14.3Z"
      />
    ),
  },
  video: {
    hue: 308,
    chroma: 0.16,
    ink: solid(
      "M7.25 9.75c0-.75.8-1.2 1.45-.82l4.3 2.6c.62.37.62 1.27 0 1.64l-4.3 2.6a.95.95 0 0 1-1.45-.82Z",
    ),
  },
  audio: {
    hue: 12,
    chroma: 0.17,
    ink: line(
      "M6.7 11.75v1.2M8.35 10.55v3.6M10 9.45v5.8M11.65 10.55v3.6M13.3 11.75v1.2",
      1.1,
    ),
  },
  code: {
    hue: 222,
    chroma: 0.12,
    ink: line("M8.3 10l-2 2.3 2 2.3M11.7 10l2 2.3-2 2.3", 1.5),
  },
  data: {
    hue: 188,
    chroma: 0.11,
    ink: line(
      "M8.7 9.3c-1.3 0-1.3.5-1.3 1.4 0 1-.2 1.6-1 1.6.8 0 1 .6 1 1.6 0 .9 0 1.4 1.3 1.4M11.3 9.3c1.3 0 1.3.5 1.3 1.4 0 1 .2 1.6 1 1.6-.8 0-1 .6-1 1.6 0 .9 0 1.4-1.3 1.4",
      1.25,
    ),
  },
  archive: {
    hue: 82,
    chroma: 0.11,
    ink: (
      <path
        fill="currentColor"
        fillRule="evenodd"
        d="M6.8 8.9h6.4c.4 0 .7.3.7.7v.9c0 .4-.3.7-.7.7H6.8a.7.7 0 0 1-.7-.7v-.9c0-.4.3-.7.7-.7ZM6.7 12h6.6v2.5c0 .75-.55 1.3-1.3 1.3H8c-.75 0-1.3-.55-1.3-1.3ZM9.2 12.9a.5.5 0 0 0 0 1h1.6a.5.5 0 0 0 0-1Z"
      />
    ),
  },
  other: {
    hue: 260,
    chroma: 0.02,
    ink: (
      <>
        {[7.4, 10, 12.6].map((x) => (
          <circle key={x} cx={x} cy="12.35" r="1" fill="currentColor" />
        ))}
      </>
    ),
  },
  file: { hue: 260, chroma: 0.02, ink: null },
}

export function FileGlyph({
  kind,
  size,
  className,
}: {
  kind: FileKind
  size?: number
  className?: string | undefined
}) {
  const fill = useId()
  const { hue, chroma, lift = 0, ink } = fileKinds[kind]
  return (
    <svg
      viewBox="0 0 20 20"
      width={size}
      height={size}
      aria-hidden="true"
      className={className ? `file-glyph ${className}` : "file-glyph"}
      data-file-kind={kind}
      style={
        {
          "--file-hue": hue,
          "--file-chroma": chroma,
          "--file-lift": lift,
        } as CSSProperties
      }
    >
      <defs>
        <linearGradient id={fill} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" className="file-glyph-top" />
          <stop offset="1" className="file-glyph-bottom" />
        </linearGradient>
      </defs>
      <path d={sheet} fill={`url(#${fill})`} />
      <path d={fold} className="file-glyph-fold" />
      <g
        className="file-glyph-ink"
        data-file-ink=""
        transform="translate(10 10.5) scale(.88) translate(-10 -12.35)"
      >
        {ink}
      </g>
    </svg>
  )
}

import { useId, type CSSProperties, type ReactNode } from "react"
import { Mark, MarkTile } from "../../agents/vendors/icon-lab-marks"
import "./icon-lab.css"

export type Look = "solid" | "mono" | "soft" | "mix"
const asked = new URLSearchParams(globalThis.location?.search).get("icons")
export const look: Look | null =
  asked === "solid" || asked === "mono" || asked === "soft" || asked === "mix"
    ? asked
    : null
if (look) document.documentElement.dataset.icons = look === "mix" ? "solid" : look
const askedFiles = new URLSearchParams(globalThis.location?.search).get("files")
if (look && askedFiles === "glass") document.documentElement.dataset.files = "glass"
export const greyFolders = look === "mono" || look === "mix"
const isDark = () => document.documentElement.classList.contains("dark")

export type PageShape = "tall" | "even" | "wide" | "square"
const askedShape = new URLSearchParams(globalThis.location?.search).get("page")
const shapes: Record<PageShape, { w: number; h: number; ink: number; drop: number }> = {
  tall: { w: 12.75, h: 17, ink: 0.76, drop: 0.5 },
  even: { w: 13.6, h: 17, ink: 0.82, drop: 0.5 },
  wide: { w: 15, h: 17, ink: 0.88, drop: 0.5 },
  square: { w: 16, h: 16, ink: 1, drop: 0 },
}
const shape: PageShape =
  askedShape && Object.hasOwn(shapes, askedShape) ? (askedShape as PageShape) : "wide"
const page = shapes[shape]

function pagePaths({ w, h }: { w: number; h: number }) {
  const x = 10 - w / 2
  const y = 10 - h / 2
  const r = shape === "square" ? 4.5 : 2.6
  const f = 4.6
  if (shape === "square")
    return {
      sheet: `M${x + r} ${y}h${w - 2 * r}a${r} ${r} 0 0 1 ${r} ${r}v${h - 2 * r}a${r} ${r} 0 0 1-${r} ${r}h-${w - 2 * r}a${r} ${r} 0 0 1-${r}-${r}v-${h - 2 * r}a${r} ${r} 0 0 1 ${r}-${r}Z`,
      fold: null,
    }
  return {
    sheet: `M${x + r} ${y}h${w - r - f - 0.4}q.9 0 1.5.6l${f - 1.7} ${f - 1.7}q.6.6.6 1.5v${h - r - f - 0.4}a${r} ${r} 0 0 1-${r} ${r}h-${w - 2 * r}a${r} ${r} 0 0 1-${r}-${r}v-${h - 2 * r}a${r} ${r} 0 0 1 ${r}-${r}Z`,
    fold: `M${x + w - f - 0.1} ${y + 0.02}q.65.1 1.1.58l${f - 1.7} ${f - 1.7}q.5.5.58 1.2h-${f - 2.02}a1.8 1.8 0 0 1-1.8-1.8Z`,
  }
}
const { sheet, fold } = pagePaths(page)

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

export const fileKinds: Record<
  string,
  { hue: number; c: number; l?: number; ink: ReactNode }
> = {
  document: { hue: 256, c: 0.15, ink: line("M6.9 9.6h6.2M6.9 12.3h6.2M6.9 15h3.4", 1.4) },
  page: {
    hue: 292,
    c: 0.15,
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
    c: 0.14,
    l: 0.04,
    ink: line("M7.2 15.2v-2.4M10 15.2V9.4M12.8 15.2v-4", 1.8),
  },
  text: { hue: 260, c: 0.02, ink: line("M7.2 9.5h5.6M10 9.5v5.7", 1.6) },
  word: { hue: 262, c: 0.17, ink: line("M6.4 9.8l1.7 5.2L10 10.9l1.9 4.1 1.7-5.2", 1.5) },
  spreadsheet: {
    hue: 152,
    c: 0.13,
    ink: solid(
      "M6.9 9h2.4v2.6H6.3V9.6c0-.33.27-.6.6-.6ZM10.7 9h2.4c.33 0 .6.27.6.6v2h-3ZM6.3 12.9h3v2.6H6.9a.6.6 0 0 1-.6-.6ZM10.7 12.9h3v2a.6.6 0 0 1-.6.6h-2.4Z",
    ),
  },
  slides: {
    hue: 48,
    c: 0.16,
    ink: (
      <>
        {solid(
          "M6.9 8.700h6.2c.4 0 .7.3.7.7v3.4c0 .4-.3.7-.7.7H6.9a.7.7 0 0 1-.7-.7V9.400c0-.4.3-.7.7-.7Z",
        )}
        {line("M8.4 15.350h3.2", 1.3)}
      </>
    ),
  },
  pdf: { hue: 25, c: 0.19, ink: line("M7.9 15.4V9.4h2.5a1.9 1.9 0 0 1 0 3.8H7.9", 1.6) },
  image: {
    hue: 350,
    c: 0.16,
    ink: (
      <path
        fill="currentColor"
        fillRule="evenodd"
        d="M7.6 8.9h4.8a1.5 1.5 0 0 1 1.5 1.5v3.9a1.5 1.5 0 0 1-1.5 1.5H7.6a1.5 1.5 0 0 1-1.5-1.5v-3.9a1.5 1.5 0 0 1 1.5-1.5ZM8.5 10.2a.95.95 0 1 0 0 1.900.95.95 0 0 0 0-1.900ZM7.3 14.7h5.4v-1.200L11.300 11.900 9.200 14.100 8.400 13.400 7.300 14.300Z"
      />
    ),
  },
  video: {
    hue: 308,
    c: 0.16,
    ink: solid(
      "M7.250 9.750c0-.75.8-1.200 1.450-.82l4.300 2.600c.62.37.62 1.270 0 1.640l-4.300 2.600a.95.95 0 0 1-1.450-.82Z",
    ),
  },
  audio: {
    hue: 12,
    c: 0.17,
    ink: line(
      "M6.700 11.750v1.200M8.350 10.550v3.600M10 9.450v5.800M11.650 10.550v3.600M13.300 11.750v1.200",
      1.1,
    ),
  },
  code: { hue: 222, c: 0.12, ink: line("M8.3 10l-2 2.3 2 2.3M11.7 10l2 2.3-2 2.3", 1.5) },
  data: {
    hue: 188,
    c: 0.11,
    ink: line(
      "M8.7 9.3c-1.3 0-1.3.5-1.3 1.4 0 1-.2 1.6-1 1.6.8 0 1 .6 1 1.6 0 .9 0 1.4 1.3 1.4M11.3 9.3c1.3 0 1.3.5 1.3 1.4 0 1 .2 1.6 1 1.6-.8 0-1 .6-1 1.6 0 .9 0 1.4-1.3 1.4",
      1.25,
    ),
  },
  archive: {
    hue: 82,
    c: 0.11,
    ink: (
      <path
        fill="currentColor"
        fillRule="evenodd"
        d="M6.800 8.900h6.400c.4 0 .7.3.7.7v.9c0 .4-.3.7-.7.7H6.800a.7.7 0 0 1-.7-.7v-.9c0-.4.3-.7.7-.7ZM6.700 12h6.600v2.500c0 .75-.55 1.300-1.300 1.300H8c-.75 0-1.300-.55-1.300-1.300ZM9.200 12.900a.5.5 0 0 0 0 1h1.600a.5.5 0 0 0 0-1Z"
      />
    ),
  },
  other: {
    hue: 260,
    c: 0.02,
    ink: (
      <>
        {[7.4, 10, 12.6].map((x) => (
          <circle key={x} cx={x} cy="12.35" r="1" fill="currentColor" />
        ))}
      </>
    ),
  },
  file: { hue: 260, c: 0.02, ink: null },
}

export function FileGlyph({
  kind,
  size,
  className,
}: {
  kind: string
  size?: number
  className?: string | undefined
}) {
  const id = useId()
  const k = fileKinds[kind] ?? { hue: 260, c: 0.02, ink: null }
  return (
    <svg
      viewBox="0 0 20 20"
      width={size}
      height={size}
      aria-hidden="true"
      className={`lab-file ${className ?? ""}`}
      data-kind={kind}
      style={{ "--h": k.hue, "--c": k.c, "--dl": k.l ?? 0 } as CSSProperties}
    >
      <defs>
        <linearGradient id={id} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" className="lab-top" />
          <stop offset="1" className="lab-bottom" />
        </linearGradient>
      </defs>
      <path d={sheet} fill={`url(#${id})`} />
      <path d={sheet} className="lab-rim" />
      {fold ? <path d={fold} className="lab-fold" /> : null}
      <g
        className="lab-ink"
        transform={`translate(10 ${10 + page.drop}) scale(${page.ink}) translate(-10 -12.35)`}
      >
        {k.ink}
      </g>
    </svg>
  )
}

const askedTall = Number(
  new URLSearchParams(globalThis.location?.search).get("tall") ?? 12,
)
export const extra = Number.isFinite(askedTall) ? askedTall : 12
export const folderBox = `0 0 120 ${90 + extra}`
export const back = `M4 15.5C4 9.7 6.7 7 12.5 7h23.2c3 0 5.2.9 7.3 2.9l3.6 3.4c1.6 1.5 3.2 2.1 5.4 2.1h55.5c5.8 0 8.5 2.7 8.5 8.5V${75 + extra}c0 5.8-2.7 8.5-8.5 8.5h-95c-5.8 0-8.5-2.7-8.5-8.5Z`
export const frontFrom = (top: number) =>
  `M4 ${top + 8.5}c0-5.8 2.7-8.5 8.5-8.5h95c5.8 0 8.5 2.7 8.5 8.5V${75.5 + extra}c0 6.3-2.9 9.5-9.5 9.5h-93c-6.6 0-9.5-3.2-9.5-9.5Z`
export const front = frontFrom(31)

export function FolderArt({
  hue,
  paper,
  children,
}: {
  hue: number | null
  paper?: number | undefined
  children?: ReactNode
}) {
  const id = useId()
  return (
    <span
      data-icons={look === "mix" ? "mono" : undefined}
      data-paper={paper === undefined ? undefined : ""}
      className={`lab-folder ${look === "mix" && isDark() ? "dark" : ""}`}
      style={
        {
          "--h": hue ?? 260,
          "--ph": paper,
          "--fc": hue === null ? 0.01 : undefined,
        } as CSSProperties
      }
    >
      <svg viewBox={folderBox} aria-hidden="true">
        <defs>
          <linearGradient id={`${id}f`} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" className="lab-ftop" />
            <stop offset="1" className="lab-fbottom" />
          </linearGradient>
          <linearGradient id={`${id}b`} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" className="lab-btop" />
            <stop offset="1" className="lab-bbottom" />
          </linearGradient>
          <linearGradient id={`${id}e`} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" stopColor="#fff" className="lab-edge" />
            <stop offset=".35" stopColor="#fff" stopOpacity="0" />
          </linearGradient>
          <linearGradient id={`${id}p`} x1="0" y1="0" x2="0" y2="1">
            <stop offset=".15" stopColor="var(--paper)" stopOpacity=".95" />
            <stop offset="1" stopColor="var(--paper)" stopOpacity="0" />
          </linearGradient>
          <clipPath id={`${id}c`}>
            <path d={front} />
          </clipPath>
          <filter id={`${id}g`} x="-20%" y="-20%" width="140%" height="140%">
            <feGaussianBlur stdDeviation="4.5" />
          </filter>
        </defs>
        <path d={back} fill={`url(#${id}b)`} />
        <g className="lab-papers">
          <rect className="lab-paper2" x="17" y="19" width="86" height="50" rx="4" />
          <rect className="lab-paper" x="12" y="24.500" width="96" height="50" rx="4" />
        </g>
        <g clipPath={`url(#${id}c)`} className="lab-frost">
          <path d={back} fill={`url(#${id}b)`} />
          <g filter={`url(#${id}g)`}>
            <rect x="13" y="20" width="94" height="52" rx="6" fill={`url(#${id}p)`} />
          </g>
        </g>
        <path d={front} className="lab-front" fill={`url(#${id}f)`} />
        <path
          d={front}
          fill="none"
          stroke={`url(#${id}e)`}
          strokeWidth="1.6"
          clipPath={`url(#${id}c)`}
        />
      </svg>
      {children ? <span className="lab-folder-mark">{children}</span> : null}
    </span>
  )
}

export function FolderGlyph({
  size = 18,
  hue = null,
}: {
  size?: number
  hue?: number | null
}) {
  const id = useId()
  return (
    <svg
      viewBox="0 0 20 20"
      width={size}
      height={size}
      data-icons={look === "mix" ? "mono" : undefined}
      className={`lab-folder lab-folder-small ${look === "mix" && isDark() ? "dark" : ""}`}
      aria-hidden="true"
      style={
        { "--h": hue ?? 260, "--fc": hue === null ? 0.01 : undefined } as CSSProperties
      }
    >
      <defs>
        <linearGradient id={id} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" className="lab-ftop" />
          <stop offset="1" className="lab-fbottom" />
        </linearGradient>
      </defs>
      <path
        className="lab-sback"
        d="M1.500 5.600c0-1.700.9-2.600 2.600-2.600h2.700c.7 0 1.300.2 1.800.7l.8.7c.3.3.7.4 1.100.4h5.400c1.700 0 2.600.9 2.600 2.600v6H1.500Z"
      />
      <path
        d="M1.500 9.300c0-1.700.9-2.600 2.600-2.600h11.800c1.700 0 2.600.9 2.600 2.600v5.100c0 1.700-.9 2.600-2.600 2.600H4.100c-1.700 0-2.600-.9-2.600-2.600Z"
        fill={`url(#${id})`}
      />
    </svg>
  )
}

export function AgentFace({
  agent,
  size,
  working,
}: {
  agent: string
  size: number
  working: boolean
}) {
  const box = Math.round(size * 1.125)
  return (
    <span
      className="lab-agent"
      data-agent={agent}
      data-working={working || undefined}
      aria-hidden="true"
      style={{ width: box, height: box, "--box": `${box}px` } as CSSProperties}
    >
      {look === "solid" || look === "mix" ? (
        <MarkTile agent={agent} />
      ) : (
        <Mark agent={agent} onColour={false} />
      )}
    </span>
  )
}

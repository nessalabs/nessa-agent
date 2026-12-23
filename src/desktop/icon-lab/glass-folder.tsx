import { useId } from "react"
import { back, extra, folderBox, front } from "./icon-lab"

export type GlassTint = "milk" | "mist" | "glow"

const sheets = [
  { x: 21, y: 13, w: 78, strength: 0.55 },
  { x: 14, y: 20.5, w: 92, strength: 1 },
] as const

export function GlassFolder({ tint, hue }: { tint: GlassTint; hue: number }) {
  const id = useId()
  const dark = document.documentElement.classList.contains("dark")
  const url = (name: string) => `url(#${id}${name})`
  const grey = (l: number) => `oklch(${l} 0.004 260)`
  const sheet =
    tint === "mist"
      ? `oklch(${dark ? 0.88 : 0.84} ${dark ? 0.075 : 0.085} ${hue})`
      : dark
        ? `oklch(0.95 0.008 ${hue})`
        : "#fff"
  const base = dark ? grey(0.28) : grey(0.86)
  const [sheetTop, sheetBottom] = dark ? [0.72, 0.34] : [0.96, 0.7]
  const through = dark ? (tint === "mist" ? 0.4 : 0.32) : 0.8
  const [paneTop, paneBottom] = dark ? [0.17, 0.05] : [0.5, 0.18]
  return (
    <svg viewBox={folderBox} aria-hidden="true">
      <defs>
        <linearGradient id={`${id}back`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor={dark ? grey(0.34) : grey(0.8)} />
          <stop offset="1" stopColor={dark ? grey(0.26) : grey(0.74)} />
        </linearGradient>
        <linearGradient id={`${id}sheet`} x1="0" y1="0" x2="0" y2=".5">
          <stop offset="0" stopColor={sheet} stopOpacity={sheetTop} />
          <stop offset="1" stopColor={sheet} stopOpacity={sheetBottom} />
        </linearGradient>
        <linearGradient id={`${id}lip`} x1="0" y1="0" x2="0" y2=".3">
          <stop offset="0" stopColor="#fff" stopOpacity={dark ? 0.6 : 1} />
          <stop offset="1" stopColor="#fff" stopOpacity="0" />
        </linearGradient>
        <linearGradient id={`${id}pane`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#fff" stopOpacity={paneTop} />
          <stop offset="1" stopColor="#fff" stopOpacity={paneBottom} />
        </linearGradient>
        <linearGradient id={`${id}edge`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#fff" stopOpacity={dark ? 0.42 : 0.95} />
          <stop offset=".45" stopColor="#fff" stopOpacity={dark ? 0.06 : 0.3} />
          <stop offset="1" stopColor="#fff" stopOpacity={dark ? 0.1 : 0.3} />
        </linearGradient>
        <clipPath id={`${id}clip`}>
          <path d={front} />
        </clipPath>
        <filter id={`${id}blur`} x="-30%" y="-30%" width="160%" height="160%">
          <feGaussianBlur stdDeviation="6.500" />
        </filter>
        <filter id={`${id}far`} x="-60%" y="-90%" width="220%" height="280%">
          <feGaussianBlur stdDeviation="13" />
        </filter>
      </defs>
      <path d={back} fill={url("back")} />
      {sheets.map(({ x, y, w, strength }) => (
        <g key={x} opacity={strength}>
          <rect x={x} y={y} width={w} height="56" rx="5" fill={url("sheet")} />
          <rect
            x={x + 0.4}
            y={y + 0.4}
            width={w - 0.8}
            height="55"
            rx="4.600"
            fill="none"
            stroke={url("lip")}
            strokeWidth=".8"
          />
        </g>
      ))}
      <path d={front} fill={base} />
      <g clipPath={url("clip")}>
        <rect
          x="14"
          y="14"
          width="92"
          height={56 + extra}
          rx="8"
          fill={sheet}
          opacity={through}
          filter={url("blur")}
        />
        {tint === "glow" ? (
          <ellipse
            cx="60"
            cy={80 + extra}
            rx="58"
            ry="24"
            fill={`oklch(${dark ? 0.68 : 0.76} 0.14 ${hue})`}
            opacity={dark ? 0.5 : 0.6}
            filter={url("far")}
          />
        ) : null}
      </g>
      <path d={front} fill={url("pane")} />
      <path
        d={front}
        fill="none"
        stroke={url("edge")}
        strokeWidth="1.600"
        clipPath={url("clip")}
      />
    </svg>
  )
}

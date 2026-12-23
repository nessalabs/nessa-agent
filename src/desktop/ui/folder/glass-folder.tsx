import { useId, type CSSProperties } from "react"
import "./glass-folder.css"

const back =
  "M4 15.5C4 9.7 6.7 7 12.5 7h23.2c3 0 5.2.9 7.3 2.9l3.6 3.4c1.6 1.5 3.2 2.1 5.4 2.1h55.5c5.8 0 8.5 2.7 8.5 8.5V87c0 5.8-2.7 8.5-8.5 8.5h-95C6.7 95.5 4 92.8 4 87Z"
const front =
  "M4 39.5c0-5.8 2.7-8.5 8.5-8.5h95c5.8 0 8.5 2.7 8.5 8.5v48c0 6.3-2.9 9.5-9.5 9.5h-93C6.9 97 4 93.8 4 87.5Z"

export function GlassFolder({ hue }: { hue: number | null }) {
  const id = useId()
  const url = (name: string) => `url(#${id}${name})`
  return (
    <svg
      viewBox="0 0 120 102"
      aria-hidden="true"
      className="glass-folder"
      data-neutral={hue === null || undefined}
      style={{ "--folder-hue": hue ?? 260 } as CSSProperties}
    >
      <defs>
        <linearGradient id={`${id}back`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" className="glass-folder-back-top" />
          <stop offset="1" className="glass-folder-back-bottom" />
        </linearGradient>
        <linearGradient id={`${id}sheet`} x1="0" y1="0" x2="0" y2=".5">
          <stop offset="0" className="glass-folder-sheet-top" />
          <stop offset="1" className="glass-folder-sheet-bottom" />
        </linearGradient>
        <linearGradient id={`${id}lip`} x1="0" y1="0" x2="0" y2=".3">
          <stop offset="0" stopColor="#fff" className="glass-folder-lip" />
          <stop offset="1" stopColor="#fff" stopOpacity="0" />
        </linearGradient>
        <linearGradient id={`${id}pane`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#fff" className="glass-folder-pane-top" />
          <stop offset="1" stopColor="#fff" className="glass-folder-pane-bottom" />
        </linearGradient>
        <linearGradient id={`${id}edge`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#fff" className="glass-folder-edge-top" />
          <stop offset=".45" stopColor="#fff" className="glass-folder-edge-middle" />
          <stop offset="1" stopColor="#fff" className="glass-folder-edge-bottom" />
        </linearGradient>
        <clipPath id={`${id}front`}>
          <path d={front} />
        </clipPath>
        <clipPath id={`${id}inside`}>
          <path d={back} />
        </clipPath>
        <filter id={`${id}frost`} x="-30%" y="-30%" width="160%" height="160%">
          <feGaussianBlur stdDeviation="6.5" />
        </filter>
        <filter id={`${id}far`} x="-60%" y="-90%" width="220%" height="280%">
          <feGaussianBlur stdDeviation="13" />
        </filter>
        <filter id={`${id}shade`} x="-10%" y="-10%" width="120%" height="120%">
          <feGaussianBlur stdDeviation="1.8" />
        </filter>
      </defs>
      <path d={back} fill={url("back")} />
      <g className="glass-folder-sheets">
        <Sheet
          x={21}
          y={13}
          width={78}
          opacity={0.55}
          fill={url("sheet")}
          lip={url("lip")}
        />
        <Sheet
          x={14}
          y={20.5}
          width={92}
          opacity={1}
          fill={url("sheet")}
          lip={url("lip")}
        />
      </g>
      <g clipPath={url("inside")} className="glass-folder-shade">
        <path d={front} transform="translate(0 -1.5)" filter={url("shade")} />
      </g>
      <path d={front} className="glass-folder-base" />
      <g clipPath={url("front")}>
        <rect
          x="14"
          y="14"
          width="92"
          height="68"
          rx="8"
          className="glass-folder-through"
          filter={url("frost")}
        />
        <ellipse
          cx="60"
          cy="92"
          rx="58"
          ry="24"
          className="glass-folder-glow"
          filter={url("far")}
        />
      </g>
      <path d={front} fill={url("pane")} />
      <path
        d={front}
        fill="none"
        stroke={url("edge")}
        strokeWidth="1.6"
        clipPath={url("front")}
      />
      <path d={front} className="glass-folder-outline" />
    </svg>
  )
}

function Sheet({
  x,
  y,
  width,
  opacity,
  fill,
  lip,
}: {
  x: number
  y: number
  width: number
  opacity: number
  fill: string
  lip: string
}) {
  return (
    <g opacity={opacity}>
      <rect x={x} y={y} width={width} height="56" rx="5" fill={fill} />
      <rect
        x={x + 0.4}
        y={y + 0.4}
        width={width - 0.8}
        height="55.2"
        rx="4.6"
        fill="none"
        stroke={lip}
        strokeWidth=".8"
      />
    </g>
  )
}

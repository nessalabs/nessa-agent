import { useId, type CSSProperties, type PointerEvent } from "react"
import type { DefinitionKind } from "../model/definition"
import { hues, type Hue, type Icon, type Look, type Shape } from "../model/look"

const rr = (x: number, y: number, w: number, h: number, r: number) =>
  `M${x + r} ${y}h${w - 2 * r}a${r} ${r} 0 0 1 ${r} ${r}v${h - 2 * r}a${r} ${r} 0 0 1 ${-r} ${r}h${2 * r - w}a${r} ${r} 0 0 1 ${-r} ${-r}v${2 * r - h}a${r} ${r} 0 0 1 ${r} ${-r}z`
const disc = (x: number, y: number, r: number) =>
  `M${x - r} ${y}a${r} ${r} 0 1 0 ${2 * r} 0a${r} ${r} 0 1 0 ${-2 * r} 0z`
interface Glyph {
  front: string
  at: readonly [number, number]
  wide: number
  mark?: string
  dots?: string
}
const glyphs: Readonly<Record<Icon, Glyph>> = {
  review: {
    at: [30, 29],
    wide: 29,
    front: disc(30, 29, 14),
    mark: "M24 29.5l4.2 4.2 8-8.6",
  },
  news: {
    at: [24, 26],
    wide: 36,
    front:
      "M12 19.5h6.5L32 11.6c2.6-1.5 5 0 5 2.8v23.2c0 2.8-2.4 4.3-5 2.8L18.500 32.500H12a6 6 0 0 1-6-6v-1a6 6 0 0 1 6-6z",
    mark: "M42 22.500c1.600 2.200 1.600 4.800 0 7",
  },
  test: {
    at: [20.9, 25.5],
    wide: 38,
    front:
      "M15.500 7h11a3 3 0 0 1 1.500 5.600V20l8.800 15.200c2.300 4-.6 8.800-5.200 8.800H10.400c-4.600 0-7.500-4.800-5.200-8.800L14 20v-7.400A3 3 0 0 1 15.500 7z",
    dots: disc(16, 35, 2.6) + disc(24.5, 31, 2) + disc(25, 38, 1.6),
  },
  words: {
    at: [26, 30],
    wide: 35,
    front:
      "M21 16h13a11.500 11.500 0 0 1 8 19.700l.5 6c.2 2-1.900 3-3.400 1.900L34 40H21a12 12 0 0 1 0-24z",
    dots: disc(20, 28, 2.3) + disc(27.5, 28, 2.3) + disc(35, 28, 2.3),
  },
  look: {
    at: [21, 28],
    wide: 36,
    front:
      "M21 11c10 0 18 7 18 16 0 5-3.600 8-8 8h-3.500c-2.600 0-3.800 2.200-2.800 4.400 1 2.400-.5 4.600-3.200 4.600C11 44 3 37 3 27.500S11 11 21 11z",
    dots: disc(12, 26, 2.7) + disc(19, 19.5, 2.7) + disc(28, 21, 2.7),
  },
  logs: {
    at: [21, 29],
    wide: 33,
    front: rr(5, 15, 32, 28, 9),
    mark: "M13 25l4.500 4-4.500 4M22.500 34h7",
  },
  data: {
    at: [21.5, 30],
    wide: 33,
    front: rr(5, 17, 33, 26, 11),
    mark: "M13 30h17",
    dots:
      disc(14, 24.5, 1.9) + disc(14, 36, 1.9) + disc(20, 24.5, 1.9) + disc(20, 36, 1.9),
  },
  write: {
    at: [29.5, 21.5],
    wide: 32,
    front:
      "M35.200 7.600a5.500 5.500 0 0 1 7.800 0l.9.9a5.500 5.500 0 0 1 0 7.800L26 34.200c-.7.7-1.600 1.200-2.600 1.400l-6 1.200c-1.700.3-3.100-1.100-2.800-2.800l1.200-6c.2-1 .7-1.900 1.400-2.600z",
    mark: "M33 14.500l5 5",
  },
  list: {
    at: [21, 27.5],
    wide: 32,
    front: rr(6, 12, 30, 31, 9),
    mark: "M13 22l2.200 2.200 3.800-4M13 33l2.200 2.200 3.800-4M24.500 22.500h5M24.500 33.500h5",
  },
  build: {
    at: [21.5, 28],
    wide: 32,
    front:
      "M18.500 13.400a6 6 0 0 1 6 0l9.500 5.500a6 6 0 0 1 3 5.200v11a6 6 0 0 1-3 5.200l-9.500 3.500a8 8 0 0 1-6 0L9 40.300a6 6 0 0 1-3-5.200v-11a6 6 0 0 1 3-5.200z",
    mark: "M12 25l9.500 5.200L31 25M21.500 30.500V38",
  },
  picture: {
    at: [22, 28],
    wide: 34,
    front: rr(5, 14, 34, 28, 10),
    mark: "M10.500 35l7-7.500c1-1 2.400-1 3.400 0l3.600 4 2.600-2.600c1-1 2.400-1 3.400 0l3.500 3.600",
  },
  table: {
    at: [21.5, 28],
    wide: 33,
    front: rr(5, 13, 33, 30, 9),
    mark: "M12 23h19M12 32.500h19M20 23v13",
  },
  find: {
    at: [21, 27],
    wide: 33,
    front: disc(21, 27, 16.5),
    dots: "M28.600 17.800c.9-.4 1.800.5 1.400 1.400l-4.600 10.400c-.2.5-.6.9-1.100 1.100L14 35.300c-.9.4-1.800-.5-1.400-1.400l4.600-10.400c.2-.5.6-.9 1.100-1.100z",
  },
  book: {
    at: [20, 27],
    wide: 32,
    front: rr(5, 11, 30, 32, 9),
    mark: "M13.500 21h12.500M13.500 28h8",
  },
}
export const tint = (hue: Hue) => ({ "--h": hues[hue] }) as CSSProperties

type P = readonly [number, number]
const n1 = (n: number) => Math.round(n * 10) / 10
const spot = (deg: number, r: number, cy = 60): P => [
  60 + r * Math.sin((deg * Math.PI) / 180),
  cy - r * Math.cos((deg * Math.PI) / 180),
]
const soft = (points: readonly P[], round: (i: number) => number) =>
  points
    .map((p, i) => {
      const near = (q: P) => {
        const d = Math.hypot(q[0] - p[0], q[1] - p[1]),
          k = Math.min(round(i), d / 2) / d
        return `${n1(p[0] + (q[0] - p[0]) * k)} ${n1(p[1] + (q[1] - p[1]) * k)}`
      }
      return `${i ? "L" : "M"}${near(points[(i || points.length) - 1])}Q${n1(p[0])} ${n1(p[1])} ${near(points[(i + 1) % points.length])}`
    })
    .join("") + "z"
const wave = (petals: number, r: number, deep: number) =>
  "M" +
  Array.from({ length: 120 }, (_, i) =>
    spot(i * 3, r + deep * Math.cos((i * 3 * petals * Math.PI) / 180))
      .map(n1)
      .join(" "),
  ).join("L") +
  "z"
const bodies: Record<Shape, string> = {
  round: disc(60, 60, 49),
  ghost:
    "M15 58a45 45 0 0 1 90 0v43c0 7-8 10-13 5l-4-4c-4-4-9-4-13 0l-6 6c-5 5-13 5-18 0l-6-6c-4-4-9-4-13 0l-4 4c-5 5-13 2-13-5z",
  cat: "M15 27c0-10 10-14 17-8l14 12c9-3 19-3 28 0l14-12c7-6 17-2 17 8v47c0 22-17 35-45 35S15 96 15 74z",
  box: rr(14, 14, 92, 92, 27),
  flower: wave(6, 47, 6),
  star: soft(
    Array.from({ length: 10 }, (_, i) => spot(i * 36, i % 2 ? 36 : 60, 64)),
    (i) => (i % 2 ? 12 : 22),
  ),
  cloud:
    "M34 102C18 102 7 91 7 77c0-13 9-22 21-24 1-20 15-34 33-34 17 0 30 11 33 27 12 2 20 12 20 25 0 18-12 31-29 31z",
  heart:
    "M60 108c-4 0-7-1.500-10-4L20 74C4 57 7 34 22 24c13-8 29-5 38 7 9-12 25-15 38-7 15 10 18 33 2 50l-30 30c-3 2.500-6 4-10 4z",
  drop: "M50 15c5-8 15-8 20 0 9 14 34 31 34 55a44 40 0 0 1-88 0c0-24 25-41 34-55z",
  pill: rr(5, 25, 110, 72, 36),
  gem: soft(
    Array.from({ length: 6 }, (_, i) => spot(i * 60, 56)),
    () => 17,
  ),
  spark: soft(
    Array.from({ length: 8 }, (_, i) => spot(i * 45, i % 2 ? 38 : 62)),
    (i) => (i % 2 ? 15 : 27),
  ),
}
const eyes: Partial<Record<Shape, number>> = {
  cat: 65,
  cloud: 66,
  heart: 55,
  drop: 68,
  star: 62,
}
export function Someone({
  look,
  className,
  happy,
}: {
  look: Look
  className?: string
  happy?: boolean
}) {
  const id = useId(),
    y = eyes[look.shape] ?? 59
  return (
    <svg
      viewBox="0 0 120 120"
      className={`defs-someone ${className ?? ""}`}
      style={tint(look.hue)}
      aria-hidden="true"
    >
      <defs>
        <linearGradient id={`${id}b`} x1="0.2" y1="0" x2="0.7" y2="1">
          <stop offset="0" stopColor="oklch(0.9 0.09 var(--h))" />
          <stop offset="0.45" stopColor="oklch(0.76 0.145 var(--h))" />
          <stop offset="1" stopColor="oklch(0.56 0.15 calc(var(--h) - 14))" />
        </linearGradient>
        <radialGradient id={`${id}s`} cx="0.32" cy="0.16" r="0.5">
          <stop offset="0" stopColor="#fff" stopOpacity="0.75" />
          <stop offset="1" stopColor="#fff" stopOpacity="0" />
        </radialGradient>
        <linearGradient id={`${id}r`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#fff" stopOpacity="0.8" />
          <stop offset="0.5" stopColor="#fff" stopOpacity="0.08" />
        </linearGradient>
      </defs>
      <path d={bodies[look.shape]} fill={`url(#${id}b)`} />
      <path d={bodies[look.shape]} fill={`url(#${id}s)`} />
      <path
        d={bodies[look.shape]}
        fill="none"
        stroke={`url(#${id}r)`}
        strokeWidth="1.5"
      />
      <g className="defs-eyes">
        <ellipse
          cx="35"
          cy={y + 12}
          rx="5.500"
          ry="3.300"
          fill="oklch(0.72 0.17 20)"
          opacity="0.4"
        />
        <ellipse
          cx="85"
          cy={y + 12}
          rx="5.500"
          ry="3.300"
          fill="oklch(0.72 0.17 20)"
          opacity="0.4"
        />
        {happy ? (
          <path
            d={`M40 ${y + 3}a6.500 6.500 0 0 1 13 0M67 ${y + 3}a6.500 6.500 0 0 1 13 0`}
            fill="none"
            stroke="oklch(0.24 0.05 var(--h))"
            strokeWidth="4.600"
            strokeLinecap="round"
          />
        ) : (
          <g className="defs-blink" fill="oklch(0.24 0.05 var(--h))">
            <ellipse cx="46.500" cy={y} rx="4.800" ry="7" />
            <ellipse cx="73.500" cy={y} rx="4.800" ry="7" />
            <circle cx="48.200" cy={y - 2.8} r="1.600" fill="#fff" />
            <circle cx="75.200" cy={y - 2.8} r="1.600" fill="#fff" />
          </g>
        )}
      </g>
    </svg>
  )
}
const behind = rr(8, 2, 32, 32, 11),
  glass = rr(4, 8, 40, 38, 14)
export function Plate({ look, size = 46 }: { look: Look; size?: number }) {
  const id = useId(),
    g = glyphs[look.icon],
    k = 21 / g.wide
  return (
    <svg
      viewBox="0 0 48 48"
      width={size}
      height={size}
      className="defs-plate"
      data-tile=""
      style={tint(look.hue)}
      aria-hidden="true"
    >
      <defs>
        <linearGradient id={`${id}b`} x1="0.1" y1="0" x2="0.8" y2="1">
          <stop offset="0" stopColor="oklch(0.86 0.14 var(--h))" />
          <stop offset="1" stopColor="oklch(0.62 0.19 calc(var(--h) - 14))" />
        </linearGradient>
        <linearGradient id={`${id}e`} x1="0" y1="0" x2="0.5" y2="1">
          <stop offset="0" stopColor="#fff" stopOpacity="0.85" />
          <stop offset="0.5" stopColor="#fff" stopOpacity="0.12" />
          <stop offset="1" stopColor="#fff" stopOpacity="0.35" />
        </linearGradient>
        <clipPath id={`${id}c`}>
          <path d={glass} />
        </clipPath>
        <filter id={`${id}f`} x="-40%" y="-40%" width="180%" height="180%">
          <feGaussianBlur stdDeviation="3.4" />
        </filter>
      </defs>
      <path className="defs-back" d={behind} fill={`url(#${id}b)`} />
      <g clipPath={`url(#${id}c)`}>
        <path className="defs-under" d={glass} />
        <path d={behind} fill={`url(#${id}b)`} filter={`url(#${id}f)`} opacity="0.85" />
        <path className="defs-frost" d={glass} />
      </g>
      <path d={glass} fill="none" stroke={`url(#${id}e)`} strokeWidth="0.8" />
      <g transform={`translate(24 27) scale(${k}) translate(${-g.at[0]} ${-g.at[1]})`}>
        <path className="defs-glyph" d={g.front} />
        {g.dots ? <path className="defs-dots" d={g.dots} /> : null}
        {g.mark ? (
          <path
            className="defs-mark"
            d={g.mark}
            data-out={look.icon === "news" || undefined}
          />
        ) : null}
      </g>
    </svg>
  )
}
export function Face({
  kind,
  look,
  size = 28,
}: {
  kind: DefinitionKind
  look: Look
  size?: number
}) {
  return kind === "skill" ? (
    <Plate look={look} size={size} />
  ) : (
    <span
      className="defs-face"
      style={{ ...tint(look.hue), width: size, height: size }}
      aria-hidden="true"
    >
      <Someone look={look} />
    </span>
  )
}
export function follow(e: PointerEvent<HTMLElement>) {
  if (!matchMedia("(hover: hover) and (prefers-reduced-motion: no-preference)").matches)
    return
  for (const el of e.currentTarget.querySelectorAll<SVGElement>(".defs-someone")) {
    const r = el.getBoundingClientRect(),
      x = e.clientX - r.left - r.width / 2,
      y = e.clientY - r.top - r.height / 2,
      d = Math.hypot(x, y) || 1,
      m = Math.min(1, d / 90)
    const eyes = el.querySelector<SVGElement>(".defs-eyes")
    if (eyes)
      eyes.style.transform = `translate(${(x / d) * 5 * m}px, ${(y / d) * 4 * m}px)`
  }
}

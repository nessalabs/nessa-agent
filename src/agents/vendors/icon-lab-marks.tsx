import { useId } from "react"
import antigravity from "./antigravity.svg?url"
import { MARKS } from "./marks"

const codexCloud =
  "M9.064 3.344a4.578 4.578 0 012.285-.312c1 .115 1.891.54 2.673 1.275.01.01.024.017.037.021a.09.09 0 00.043 0 4.55 4.55 0 013.046.275l.047.022.116.057a4.581 4.581 0 012.188 2.399c.209.51.313 1.041.315 1.595a4.24 4.24 0 01-.134 1.223.123.123 0 00.03.115c.594.607.988 1.33 1.183 2.17.289 1.425-.007 2.71-.887 3.854l-.136.166a4.548 4.548 0 01-2.201 1.388.123.123 0 00-.081.076c-.191.551-.383 1.023-.74 1.494-.9 1.187-2.222 1.846-3.711 1.838-1.187-.006-2.239-.44-3.157-1.302a.107.107 0 00-.105-.024c-.388.125-.78.143-1.204.138a4.441 4.441 0 01-1.945-.466 4.544 4.544 0 01-1.61-1.335c-.152-.202-.303-.392-.414-.617a5.81 5.81 0 01-.37-.961 4.582 4.582 0 01-.014-2.298.124.124 0 00.006-.056.085.085 0 00-.027-.048 4.467 4.467 0 01-1.034-1.651 3.896 3.896 0 01-.251-1.192 5.189 5.189 0 01.141-1.6c.337-1.112.982-1.985 1.933-2.618.212-.141.413-.251.601-.33.215-.089.43-.164.646-.227a.098.098 0 00.065-.066 4.51 4.51 0 01.829-1.615 4.535 4.535 0 011.837-1.388zm3.482 10.565a.637.637 0 000 1.272h3.636a.637.637 0 100-1.272h-3.636zM8.462 9.23a.637.637 0 00-1.106.631l1.272 2.224-1.266 2.136a.636.636 0 101.095.649l1.454-2.455a.636.636 0 00.005-.64L8.462 9.23z"

export function Mark({ agent, onColour }: { agent: string; onColour: boolean }) {
  const id = useId()
  if (agent === "codex")
    return (
      <svg viewBox="2.6 2.6 18.800 18.800" fillRule="evenodd" aria-hidden="true">
        <defs>
          <linearGradient
            gradientUnits="userSpaceOnUse"
            id={id}
            x1="12"
            x2="12"
            y1="3"
            y2="21"
          >
            <stop stopColor="#B1A7FF" />
            <stop offset=".5" stopColor="#7A9DFF" />
            <stop offset="1" stopColor="#3941FF" />
          </linearGradient>
        </defs>
        <path d={codexCloud} fill={onColour ? "#fff" : `url(#${id})`} />
      </svg>
    )
  if (agent === "antigravity") return <img src={antigravity} alt="" draggable={false} />
  const drawing = MARKS[agent]
  if (!drawing) return <span>{agent.slice(0, 1).toUpperCase()}</span>
  return (
    <svg viewBox="0 0 24 24" fillRule="evenodd" aria-hidden="true">
      <path d={drawing.path} fill={onColour ? "currentColor" : drawing.fill} />
    </svg>
  )
}

const tiles: Record<string, { stops: readonly string[]; rim: string }> = {
  claude: { stops: ["#e38b6e", "#cb6846"], rim: "rgb(0 0 0 / 14%)" },
  codex: { stops: ["#9d97ff", "#6f8dff", "#3f49f5"], rim: "rgb(0 0 0 / 14%)" },
  antigravity: { stops: ["#ffffff", "#e9eaee"], rim: "rgb(0 0 0 / 18%)" },
  kiro: { stops: ["#a868ff", "#7f35ee"], rim: "rgb(0 0 0 / 14%)" },
}
const plainTile = { stops: ["#5b5b63", "#3b3b42"], rim: "rgb(0 0 0 / 14%)" }

const artwork: Record<
  string,
  { x: number; y: number; w: number; h: number; size: number }
> = {
  claude: { x: 0, y: 0, w: 24, h: 24, size: 30 },
  codex: { x: 3, y: 3, w: 18, h: 18, size: 31 },
  antigravity: { x: 0, y: 0, w: 24, h: 24, size: 30 },
  opencode: { x: 4, y: 2, w: 16, h: 20, size: 25 },
  kiro: { x: 2, y: 0, w: 19.73, h: 24, size: 30 },
}

export function MarkTile({ agent }: { agent: string }) {
  const id = useId()
  const { stops, rim } = Object.hasOwn(tiles, agent)
    ? (tiles[agent] ?? plainTile)
    : plainTile
  const art = Object.hasOwn(artwork, agent) ? (artwork[agent] ?? null) : null
  const path = agent === "codex" ? codexCloud : MARKS[agent]?.path
  const k = art ? art.size / Math.max(art.w, art.h) : 1
  return (
    <svg viewBox="0 0 44 44" fillRule="evenodd" aria-hidden="true">
      <defs>
        <linearGradient id={id} x1="0" y1="0" x2="0" y2="1">
          {stops.map((color, at) => (
            <stop key={color} offset={at / (stops.length - 1)} stopColor={color} />
          ))}
        </linearGradient>
      </defs>
      <rect width="44" height="44" rx="12.300" fill={`url(#${id})`} />
      <rect
        x=".25"
        y=".25"
        width="43.500"
        height="43.500"
        rx="12.050"
        fill="none"
        stroke={rim}
        strokeWidth=".5"
      />
      {art ? (
        <g
          data-artwork=""
          transform={`translate(22 22) scale(${k}) translate(${-(art.x + art.w / 2)} ${-(art.y + art.h / 2)})`}
        >
          {agent === "antigravity" ? (
            <image href={antigravity} width="24" height="24" />
          ) : (
            <path d={path} fill="#fff" />
          )}
        </g>
      ) : (
        <text
          x="22"
          y="30"
          textAnchor="middle"
          fontSize="23"
          fontWeight="650"
          fill="#fff"
        >
          {agent.slice(0, 1).toUpperCase()}
        </text>
      )}
    </svg>
  )
}

export const labAgents = [
  ["vault", "claude"],
  ["Frosted", "codex"],
  ["signing", "antigravity"],
  ["Titlebar", "opencode"],
  ["Composer", "kiro"],
] as const

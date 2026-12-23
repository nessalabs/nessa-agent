import { useId } from "react"
import { agentMarkId } from "../../../onboarding/ui/agent-mark"
import type { AgentId } from "../../../onboarding/model/onboarding"
import { TILE_SIDE, tileOf, type TileArt } from "../../../agents/vendors/tiles"

const middle = TILE_SIDE / 2
const whole = { display: "block", width: "100%", height: "100%" } as const

export function placed({ x, y, width, height, size }: TileArt): string {
  const scale = size / Math.max(width, height)
  return `translate(${middle} ${middle}) scale(${scale}) translate(${-(x + width / 2)} ${-(y + height / 2)})`
}

export function AgentArt({ agent }: { agent: AgentId }) {
  const fill = useId()
  const { stops, rim, art } = tileOf(agentMarkId(agent))
  return (
    <svg
      viewBox={`0 0 ${TILE_SIDE} ${TILE_SIDE}`}
      fillRule="evenodd"
      aria-hidden="true"
      style={whole}
    >
      <defs>
        <linearGradient id={fill} x1="0" y1="0" x2="0" y2="1">
          {stops.map((colour, at) => (
            <stop key={colour} offset={at / (stops.length - 1)} stopColor={colour} />
          ))}
        </linearGradient>
      </defs>
      <rect
        width={TILE_SIDE}
        height={TILE_SIDE}
        rx="12.3"
        fill={`url(#${fill}) ${stops[0]}`}
      />
      <rect
        x=".25"
        y=".25"
        width={TILE_SIDE - 0.5}
        height={TILE_SIDE - 0.5}
        rx="12.05"
        fill="none"
        stroke={rim}
        strokeWidth=".5"
      />
      {art ? (
        <g data-agent-logo="" transform={placed(art)}>
          {"image" in art ? (
            <image href={art.image} width="24" height="24" />
          ) : (
            <path d={art.path} fill="#fff" />
          )}
        </g>
      ) : (
        <text
          x={middle}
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

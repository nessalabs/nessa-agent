import { useEffect, useId, useReducer, type CSSProperties } from "react"
import { useVisibilityPoll } from "../../../clock"
import { agentCursor } from "../../ui/icons"
import type { InputLimits } from "../model/phone-inputs"
import { arrowAfter, arrowBefore, type AgentUse } from "../model/agent-touch"

function Glass() {
  const id = useId()
  return (
    <svg className="agent-arrow-glass" viewBox={agentCursor.viewBox}>
      <defs>
        <clipPath id={`${id}in`}>
          <path d={agentCursor.outline} />
        </clipPath>
        <linearGradient id={`${id}body`} x1="0" y1="0" x2=".7" y2="1">
          <stop offset="0" stopColor="#fff" stopOpacity=".62" />
          <stop offset=".45" stopColor="#fff" stopOpacity=".08" />
          <stop offset="1" stopColor="#0b1020" stopOpacity=".2" />
        </linearGradient>
        <linearGradient id={`${id}rim`} x1="0" y1="0" x2=".8" y2="1">
          <stop offset="0" stopColor="#fff" />
          <stop offset=".5" stopColor="#fff" stopOpacity=".35" />
          <stop offset="1" stopColor="#fff" stopOpacity=".85" />
        </linearGradient>
        <filter id={`${id}shade`} x="-40%" y="-40%" width="180%" height="190%">
          <feGaussianBlur stdDeviation="24" />
        </filter>
        <filter id={`${id}soft`} x="-40%" y="-80%" width="180%" height="260%">
          <feGaussianBlur stdDeviation="9" />
        </filter>
      </defs>
      <path
        d={agentCursor.outline}
        transform="translate(0 34)"
        fill="#0b1020"
        opacity=".34"
        filter={`url(#${id}shade)`}
      />
      <path
        d={agentCursor.outline}
        fill="none"
        stroke="#0b1020"
        strokeOpacity=".28"
        strokeWidth="14"
      />
      <g clipPath={`url(#${id}in)`}>
        <path d={agentCursor.outline} fill="#9aa0aa" fillOpacity=".84" />
        <path d={agentCursor.outline} fill={`url(#${id}body)`} />
        <path
          d="M322 306Q346 262 398 274L560 332"
          fill="none"
          stroke="#fff"
          strokeOpacity=".8"
          strokeWidth="22"
          strokeLinecap="round"
          filter={`url(#${id}soft)`}
        />
        <path
          d={agentCursor.outline}
          fill="none"
          stroke={`url(#${id}rim)`}
          strokeWidth="30"
        />
      </g>
    </svg>
  )
}

function After({
  milliseconds,
  onPassed,
}: {
  milliseconds: number
  onPassed: () => void
}) {
  useVisibilityPoll({
    enabled: true,
    intervalMs: milliseconds,
    onPoll: onPassed,
    refreshOnVisible: false,
  })
  return null
}

const percent = (part: number) => `${part / 100}%`

export function AgentArrow({
  use,
  limits,
}: {
  use: AgentUse | undefined
  limits: Pick<InputLimits, "dragMs">
}) {
  const [arrow, tell] = useReducer(arrowAfter, use, arrowBefore)
  useEffect(() => tell({ type: "used", use, limits }), [use, limits])
  if (arrow.is === "away") return null
  const { at, touch, takesMs } = arrow
  const style: CSSProperties & Record<`--${string}`, string> = {
    transform: `translate(${percent(at.x)}, ${percent(at.y)})`,
    "--arrow-ms": `${arrow.is === "resting" || arrow.is === "leaving" ? 0 : takesMs}ms`,
  }
  return (
    <>
      <After
        key={`${arrow.seen} ${arrow.is}`}
        milliseconds={takesMs}
        onPassed={() => tell({ type: "passed", by: arrow })}
      />
      {arrow.is === "going" ? null : (
        <span
          key={arrow.seen}
          className="phone-touched"
          style={{ left: percent(touch.from.x), top: percent(touch.from.y) }}
        />
      )}
      <div
        className="agent-arrow"
        data-agent-arrow={arrow.is}
        data-taps={touch.to ? undefined : ""}
        style={style}
      >
        <Glass />
      </div>
    </>
  )
}

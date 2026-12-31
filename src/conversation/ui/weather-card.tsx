import { useId, useState } from "react"
import { MiniView, MiniViewNote, MiniViewTile } from "@nessa-ui/react/mini-view"
import { useNow } from "../../clock"
import type { AgentView } from "../model/agent-view"
import { clockThere } from "../model/place-time"
import {
  hourNow,
  isNight,
  rainPicture,
  skyWords,
  weatherLine,
  type Weather,
  type WeatherHour,
} from "../model/weather"
import { MovingPicture } from "./moving-picture"
import { RAIN } from "./pictures"
import { SkyGlyph } from "./sky-glyph"
import "./weather-card.css"

const HIGH = 46
const EDGE = 5
const hourOf = ({ at }: WeatherHour) => clockThere(at, { hour: "numeric" })
const shortHourOf = (hour: WeatherHour) => hourOf(hour).replace(/\s?[ap]\.?m\.?$/i, "")

const share = (index: number, count: number) => (100 * (index + 0.5)) / count
const down = (height: number) => HIGH - EDGE - height * (HIGH - 2 * EDGE)

function curve(line: readonly number[]): string {
  const points = line.map((height, index) => [share(index, line.length), down(height)])
  const [head, ...rest] = points
  const tail = points.at(-1)
  if (!head || !tail) return ""
  let from = head
  const bends = rest.map((to) => {
    const middle = ((from[0] ?? 0) + (to[0] ?? 0)) / 2
    const bend = `C${middle} ${from[1]} ${middle} ${to[1]} ${to[0]} ${to[1]}`
    from = to
    return bend
  })
  return `M0 ${head[1]}L${head[0]} ${head[1]}${bends.join("")}L100 ${tail[1]}`
}

export function WeatherCard({ view, weather }: { view: AgentView; weather: Weather }) {
  const now = hourNow(weather, useNow(60_000))
  const [picked, setPicked] = useState<{ version: string; index: number }>()
  const fillId = useId()
  const { hours, place, unit } = weather
  const { viewId, state, version } = view
  const first = hours[0]
  const last = hours.at(-1)
  if (!first || !last) return null
  if (now === undefined || state !== "open")
    return (
      <MiniViewNote
        data-view={viewId}
        data-view-state={state}
        data-weather="over"
        className="agent-view-card"
        leading={
          <MiniViewTile tone="blue">
            <SkyGlyph sky={last.sky} isNight={isNight(last)} />
          </MiniViewTile>
        }
        title={`Weather in ${place}`}
        detail={`${hourOf(first)} to ${hourOf(last)}`}
      />
    )
  const index = picked?.version === version ? picked.index : now
  const hour = hours[index] ?? first
  const line = weatherLine(weather)
  const drawn = curve(line)
  return (
    <MiniView
      label={`Weather in ${place}`}
      data-view={viewId}
      data-view-state={state}
      data-weather="open"
      className="agent-view-card agent-view picture-card weather-card"
    >
      <MovingPicture fragment={RAIN} aim={rainPicture(hour)} />
      <div className="weather-card-head">
        <span className="weather-card-degrees">{`${hour.temperature}°`}</span>
        <span className="weather-card-said">
          <SkyGlyph sky={hour.sky} isNight={isNight(hour)} />
          <span aria-live="polite" className="weather-card-sky">
            {`${skyWords[hour.sky]} at ${hourOf(hour)}`}
          </span>
          <span className="weather-card-place" title={place}>
            {place}
          </span>
        </span>
      </div>
      <div className="weather-card-hours">
        <svg
          aria-hidden="true"
          viewBox={`0 0 100 ${HIGH}`}
          preserveAspectRatio="none"
          className="weather-card-line"
        >
          <defs>
            <linearGradient id={fillId} x1="0" y1="0" x2="0" y2="1">
              <stop offset="0" stopColor="currentColor" stopOpacity=".5" />
              <stop offset="1" stopColor="currentColor" stopOpacity=".03" />
            </linearGradient>
          </defs>
          <path d={`${drawn}V${HIGH}H0Z`} fill={`url(#${fillId})`} />
          <path
            d={drawn}
            fill="none"
            stroke="currentColor"
            strokeWidth="2.5"
            vectorEffect="non-scaling-stroke"
          />
        </svg>
        <span
          aria-hidden="true"
          className="weather-card-dot"
          style={{
            transform: `translate(${share(index, hours.length)}cqw, ${down(line[index] ?? 0)}px)`,
          }}
        />
        {hours.map((each, at) => (
          <button
            key={each.at}
            type="button"
            aria-pressed={at === index}
            aria-label={`${hourOf(each)}, ${skyWords[each.sky]}, ${each.temperature} °${unit}`}
            onClick={() => setPicked({ version, index: at })}
          >
            {shortHourOf(each)}
          </button>
        ))}
      </div>
    </MiniView>
  )
}

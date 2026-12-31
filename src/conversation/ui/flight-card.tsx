import { Plane, PlaneLanding, X } from "lucide-react"
import { MiniView, MiniViewNote, MiniViewTile } from "@nessa-ui/react/mini-view"
import { useNow } from "../../clock"
import type { AgentView } from "../model/agent-view"
import { flightSaid, type Airport, type Flight } from "../model/flight"
import { clockThere } from "../model/place-time"
import { MovingPicture } from "./moving-picture"
import { CLOUDS } from "./pictures"
import "./weather-card.css"
import "./flight-card.css"

const timeOf = (at: string) => clockThere(at, { hour: "numeric", minute: "2-digit" })

const ARC = "M6 32Q60 0 114 32"
const onArc = (along: number) => {
  const left = 1 - along
  return {
    x: 6 + 108 * along,
    y: 32 * (left * left + along * along),
    turn: (Math.atan2(64 * (along - left), 108) * 180) / Math.PI,
  }
}

function End({ airport, side }: { airport: Airport; side: "from" | "to" }) {
  return (
    <span className="flight-card-end" data-side={side}>
      <span className="flight-card-city" title={airport.city}>
        {airport.city}
      </span>
      <span className="flight-card-code">{airport.code}</span>
    </span>
  )
}

export function FlightCard({ view, flight }: { view: AgentView; flight: Flight }) {
  const said = flightSaid(flight, view.state === "open", useNow(1_000))
  const { from, to, gate, number, status, who } = flight
  const gateSaid = gate === undefined ? [] : [`Gate ${gate}`]
  const route = `${from.city} to ${to.city}`
  if (said.look === "over") {
    const Icon =
      said.how === "cancelled" ? X : said.how === "ended" ? Plane : PlaneLanding
    const detail = said.at ? [...gateSaid, timeOf(said.at)].join(", ") : route
    return (
      <MiniViewNote
        data-view={view.viewId}
        data-view-state={view.state}
        data-flight={said.how}
        className="agent-view-card"
        leading={
          <MiniViewTile
            tone={said.how === "cancelled" ? "red" : "blue"}
            className="agent-view-tile"
          >
            <Icon />
          </MiniViewTile>
        }
        title={said.words}
        detail={detail}
      />
    )
  }
  const spot = onArc(said.along)
  return (
    <MiniView
      label={`Flight ${number}, ${route}`}
      data-view={view.viewId}
      data-view-state={view.state}
      data-flight="underway"
      className="agent-view-card agent-view picture-card flight-card"
    >
      <MovingPicture fragment={CLOUDS} aim={[said.along, 0]} />
      <div className="flight-card-route">
        <End airport={from} side="from" />
        <svg aria-hidden="true" viewBox="0 0 120 38" className="flight-card-arc">
          <path d={ARC} className="flight-card-ahead" />
          <path
            d={ARC}
            pathLength={1}
            strokeDasharray="1 1"
            strokeDashoffset={1 - said.along}
          />
          <circle cx="6" cy="32" r="3.5" />
          <circle cx="114" cy="32" r="3.5" opacity=".6" />
          <g transform={`translate(${spot.x} ${spot.y}) rotate(${spot.turn})`}>
            <path
              d="M9 0c0-.8-.7-1.300-1.600-1.300h-4.100L-.9-8h-1.700l2 6.700h-3.600L-5.800-3.400h-1.400l1 3.400-1 3.400h1.400l1.600-2.100h3.600l-2 6.700h1.700l4.200-6.700h4.100c.9 0 1.600-.5 1.600-1.300z"
              className="flight-card-plane"
            />
          </g>
        </svg>
        <End airport={to} side="to" />
      </div>
      <div className="flight-card-foot">
        <span className="flight-card-left">{said.words}</span>
        <span>{[...gateSaid, timeOf(said.at)].join(", ")}</span>
        <span className="flight-card-who">
          {who === undefined ? null : `${who}, `}
          <span className="flight-card-number">{number}</span>
        </span>
        {status === "delayed" ? <span>Delayed</span> : null}
      </div>
    </MiniView>
  )
}

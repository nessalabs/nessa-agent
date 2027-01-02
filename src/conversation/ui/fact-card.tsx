import type { AgentView } from "../model/agent-view"
import { FlightCard } from "./flight-card"
import { PullChecksCard } from "./pull-checks-card"
import { WeatherCard } from "./weather-card"

export default function FactCard({
  view,
  sessionId,
}: {
  view: AgentView
  sessionId?: string
}) {
  if (view.checks)
    return <PullChecksCard view={view} pull={view.checks} sessionId={sessionId} />
  if (view.weather) return <WeatherCard view={view} weather={view.weather} />
  if (view.flight) return <FlightCard view={view} flight={view.flight} />
  return null
}

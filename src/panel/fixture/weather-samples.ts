import type { AgentView } from "../../conversation"

type Flight = NonNullable<AgentView["flight"]>
type Sky = NonNullable<AgentView["weather"]>["hours"][number]["sky"]

const HOUR_MS = 60 * 60 * 1_000

const thereAt = (ms: number, offset = -8) => {
  const wall = new Date(ms + offset * HOUR_MS).toISOString().slice(0, 19)
  return `${wall}${offset < 0 ? "-" : "+"}${String(Math.abs(offset)).padStart(2, "0")}:00`
}

const wet: readonly Sky[] = [
  "clear",
  "cloudy",
  "drizzle",
  "rain",
  "heavy_rain",
  "heavy_rain",
  "rain",
  "drizzle",
]

const skies: Readonly<Record<string, readonly Sky[]>> = {
  rain: [...wet.slice(3), ...wet.slice(0, 3)],
  dry: ["clear", "clear", "cloudy", "cloudy", "clear", "clear", "cloudy", "clear"],
  drizzle: ["drizzle", "drizzle", "cloudy", "clear"],
  cloudy: ["cloudy", "rain", "drizzle", "clear"],
  snow: ["snow", "snow", "cloudy"],
  long: wet,
  over: wet,
  tomorrow: wet,
  "weather-ended": wet,
}

const starts: Readonly<Record<string, number>> = { over: -20, tomorrow: 16 }

const weatherOf = (name: string, now: number) => ({
  place: name === "long" ? "Llanfairpwllgwyngyll, Isle of Anglesey" : "Vancouver",
  unit: "C" as const,
  hours: (skies[name] ?? wet).map((sky, index) => ({
    at: thereAt(now - (now % HOUR_MS) + (index + (starts[name] ?? 0)) * HOUR_MS),
    temperature: name === "snow" ? -12 - index : 9 - index,
    sky,
  })),
})

const flights: Readonly<
  Record<string, { from: number; to: number; who?: string; status?: Flight["status"] }>
> = {
  waiting: { from: 2.2, to: 6 },
  air: { from: -2.6, to: 1.6 },
  delayed: { from: 0.4, to: 5, status: "delayed" },
  "flight-long": { from: -9, to: 3, who: "Bartholomew Featherstonehaugh" },
  due: { from: -6, to: -0.2 },
  landed: { from: -6, to: -0.2, status: "landed" },
  cancelled: { from: 2, to: 6, status: "cancelled" },
}

const flightOf = (name: string, now: number): Flight => {
  const {
    from,
    to,
    status = "on_time",
    who = "Maya",
  } = flights[name] ?? { from: 0, to: 1 }
  const isLong = name === "flight-long"
  return {
    who,
    number: "AC 121",
    from: { code: "YVR", city: isLong ? "San Francisco International" : "Vancouver" },
    to: { code: "YYZ", city: isLong ? "Thiruvananthapuram" : "Toronto" },
    departs: thereAt(now + from * HOUR_MS),
    lands: thereAt(now + to * HOUR_MS, -5),
    gate: "B22",
    status,
  }
}

export const SAMPLE_NOW = Date.UTC(2026, 11, 31, 1, 20)

export const flightNames = Object.keys(flights)

export const sampleView = (name: string): AgentView => ({
  viewId: "0123456789abcdef0123456789abcdef",
  version: "1.0",
  state: name === "weather-ended" ? "ended" : "open",
  fallback: "What is on the card.",
  ...(Object.hasOwn(flights, name)
    ? { kind: "flight", flight: flightOf(name, SAMPLE_NOW) }
    : { kind: "weather", weather: weatherOf(name, SAMPLE_NOW) }),
})

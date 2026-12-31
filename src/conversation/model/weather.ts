import { hourThere, momentOf } from "./place-time"

export type Sky = "clear" | "cloudy" | "drizzle" | "rain" | "heavy_rain" | "snow"

export type WeatherHour = { at: string; temperature: number; sky: Sky }

export type Weather = { place: string; unit: "C" | "F"; hours: WeatherHour[] }

export const skyWords: Readonly<Record<Sky, string>> = {
  clear: "Clear",
  cloudy: "Cloudy",
  drizzle: "A few drops",
  rain: "Rain",
  heavy_rain: "Heavy rain",
  snow: "Snow",
}

const wetness: Readonly<Record<Sky, number>> = {
  clear: 0,
  cloudy: 0,
  drizzle: 0.15,
  snow: 0.45,
  rain: 0.55,
  heavy_rain: 0.9,
}

export const LAST_HOUR_MS = 60 * 60 * 1_000

export function hourNow({ hours }: Weather, nowMs: number): number | undefined {
  const last = hours.at(-1)
  if (!last || nowMs >= momentOf(last.at) + LAST_HOUR_MS) return undefined
  return Math.max(0, hours.filter(({ at }) => momentOf(at) <= nowMs).length - 1)
}

export function weatherLine({ hours }: Weather): number[] {
  const wet = hours.map(({ sky }) => wetness[sky])
  if (wet.some((each) => each > 0)) return wet
  const degrees = hours.map(({ temperature }) => temperature)
  const [least, most] = [Math.min(...degrees), Math.max(...degrees)]
  return degrees.map((each) =>
    most === least ? 0.5 : 0.1 + (0.8 * (each - least)) / (most - least),
  )
}

export function smoothSlopes(line: readonly number[]): number[] {
  const steps = line.slice(1).map((to, index) => to - (line[index] ?? to))
  return line.map((_, index) => {
    const before = steps[index - 1] ?? steps[index] ?? 0
    const after = steps[index] ?? before
    return before * after <= 0 ? 0 : (2 * before * after) / (before + after)
  })
}

export const isNight = ({ at }: WeatherHour): boolean =>
  hourThere(at) >= 20 || hourThere(at) < 6

export const rainPicture = ({ sky }: WeatherHour): readonly [number, number] => [
  sky === "clear" ? 0 : sky === "cloudy" ? 0.6 : 1,
  sky === "snow" ? 0 : wetness[sky],
]

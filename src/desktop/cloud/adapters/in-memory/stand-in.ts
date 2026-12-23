import { CloudRefused, inRun, type CloudRefusal } from "../../model/refusal"

export type Weather =
  | { readonly kind: "fine" }
  | { readonly kind: "slow"; readonly ms: number }
  | { readonly kind: "offline" }
  | { readonly kind: "absent" }
  | { readonly kind: "malformed" }
  | { readonly kind: "lost" }
  | { readonly kind: "outage" }
  | { readonly kind: "refused"; readonly refusal: CloudRefusal }

export interface StandInPorts {
  readonly now: () => number
  readonly after: (ms: number, run: () => void) => () => void
  readonly weather?: () => Weather
}

export interface StandIn<Change> {
  readonly answer: <T>(read: () => T) => Promise<T>
  readonly change: (requestId: string, change: Change) => Promise<void>
  readonly once: <T>(requestId: string, asked: unknown, run: () => T) => Promise<T>
  readonly follow: (changed: () => void) => () => void
  readonly tell: () => void
}

const FAILED_RUN = "7K2MQ4RT9XWB"

const fine: Weather = { kind: "fine" }

function before(weather: Weather): void {
  if (weather.kind === "offline") throw new CloudRefused({ kind: "offline" })
  if (weather.kind === "absent") throw new CloudRefused({ kind: "not_available" })
  if (weather.kind === "refused") throw new CloudRefused(weather.refusal)
}

function outage(refusal: CloudRefusal): CloudRefused {
  return new CloudRefused(inRun(refusal, FAILED_RUN))
}

function afterwards(weather: Weather): void {
  if (weather.kind === "malformed") throw new CloudRefused({ kind: "malformed" })
  if (weather.kind === "lost") throw outage({ kind: "unanswered" })
  if (weather.kind === "outage") throw outage({ kind: "unavailable" })
}

export function standIn<Change>(
  { after, weather = () => fine }: StandInPorts,
  apply: (change: Change) => void,
): StandIn<Change> {
  const done = new Map<string, { readonly asked: string; readonly gave: unknown }>()
  const listeners = new Set<() => void>()
  const tell = () => {
    for (const listener of [...listeners]) listener()
  }
  const inWeather = async <T>(run: () => T): Promise<T> => {
    const met = weather()
    if (met.kind === "slow")
      await new Promise<void>((resolve) => void after(met.ms, resolve))
    before(met)
    const value = run()
    afterwards(met)
    return value
  }
  const once = <T>(requestId: string, wanted: unknown, run: () => T) =>
    inWeather(() => {
      const asked = JSON.stringify(wanted)
      const already = done.get(requestId)
      if (already?.asked === asked) return already.gave as T
      if (already !== undefined) throw new CloudRefused({ kind: "not_allowed" })
      const gave = run()
      done.set(requestId, { asked, gave })
      tell()
      return gave
    })
  return {
    answer: inWeather,
    once,
    change: (requestId, change) => once(requestId, change, () => apply(change)),
    follow: (changed) => {
      listeners.add(changed)
      return () => listeners.delete(changed)
    },
    tell,
  }
}

export function pageOf<T>(
  all: readonly T[],
  size: number,
  after: string | undefined,
): { readonly items: readonly T[]; readonly next?: string } {
  const from = after === undefined ? 0 : Number(after)
  if (!Number.isInteger(from) || from < 0 || from > all.length)
    throw new CloudRefused({ kind: "not_allowed" })
  const to = from + size
  return {
    items: all.slice(from, to),
    ...(to < all.length ? { next: String(to) } : {}),
  }
}

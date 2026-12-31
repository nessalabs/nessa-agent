import { inWords, momentOf } from "./place-time"

export type Airport = { code: string; city: string }

export type Flight = {
  who?: string
  number: string
  from: Airport
  to: Airport
  departs: string
  lands: string
  gate?: string
  status: "on_time" | "delayed" | "landed" | "cancelled"
}

export type FlightSaid =
  | {
      readonly look: "underway"
      readonly along: number
      readonly words: string
      readonly at: string
    }
  | {
      readonly look: "over"
      readonly how: "landed" | "due" | "cancelled" | "ended"
      readonly words: string
      readonly at?: string
    }

export function flightSaid(flight: Flight, isOpen: boolean, nowMs: number): FlightSaid {
  const { departs, lands, number, status, who } = flight
  const name = who ?? number
  if (status === "cancelled")
    return { look: "over", how: "cancelled", words: `Flight ${number} was cancelled` }
  if (status === "landed")
    return { look: "over", how: "landed", words: `${name} landed`, at: lands }
  if (!isOpen) return { look: "over", how: "ended", words: `Flight ${number}` }
  const [leaves, arrives] = [momentOf(departs), momentOf(lands)]
  if (nowMs >= arrives)
    return { look: "over", how: "due", words: `${name} was due to land`, at: lands }
  if (nowMs < leaves)
    return {
      look: "underway",
      along: 0,
      words: `Leaves in ${inWords(leaves - nowMs)}`,
      at: departs,
    }
  return {
    look: "underway",
    along: (nowMs - leaves) / (arrives - leaves),
    words: `Lands in ${inWords(arrives - nowMs)}`,
    at: lands,
  }
}

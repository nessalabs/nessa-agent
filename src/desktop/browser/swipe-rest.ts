import { storedPreference } from "../adapters/stored-preference"

export const swipeRests = [
  { id: "1s", label: "After 1 second", ms: 1_000 },
  { id: "2s", label: "After 2 seconds", ms: 2_000 },
  { id: "3s", label: "After 3 seconds", ms: 3_000 },
  { id: "5s", label: "After 5 seconds", ms: 5_000 },
  { id: "click", label: "Only on click", ms: null },
] as const

export type SwipeRest = (typeof swipeRests)[number]["id"]

export function parseSwipeRest(stored: unknown): SwipeRest {
  return swipeRests.find(({ id }) => id === stored)?.id ?? "2s"
}

export function restMs(rest: SwipeRest): number | null {
  return swipeRests.find(({ id }) => id === rest)?.ms ?? null
}

export const swipeRestPreference = storedPreference<SwipeRest>({
  key: "nessa.browser-swipe-rest",
  event: "nessa:browser-swipe-rest",
  parse: parseSwipeRest,
})

export function useSwipeRest() {
  return swipeRestPreference.usePreference()
}

import type { FilePart } from "./transcript"

export interface OutputPin {
  readonly sessionId: string
  readonly name: string
  readonly digest: string
  readonly mimeType: string
  readonly size: number
}

export const MAX_OUTPUT_PINS = 24

export interface PublishedListing {
  readonly published?: readonly Pick<FilePart, "name" | "digest">[]
  readonly publishedTotal?: number
}

export function samePin(
  pin: OutputPin,
  sessionId: string,
  file: Pick<FilePart, "name" | "digest">,
): boolean {
  return (
    pin.sessionId === sessionId && pin.digest === file.digest && pin.name === file.name
  )
}

export function isPinned(
  pins: readonly OutputPin[],
  sessionId: string,
  file: Pick<FilePart, "name" | "digest">,
): boolean {
  return pins.some((pin) => samePin(pin, sessionId, file))
}

export function pinOutput(
  pins: readonly OutputPin[],
  sessionId: string,
  file: Pick<FilePart, "name" | "digest" | "mimeType" | "size">,
): readonly OutputPin[] {
  if (isPinned(pins, sessionId, file)) return pins
  const pin: OutputPin = {
    sessionId,
    name: file.name,
    digest: file.digest,
    mimeType: file.mimeType,
    size: file.size,
  }
  return [...pins, pin].slice(-MAX_OUTPUT_PINS)
}

export function unpinOutput(
  pins: readonly OutputPin[],
  sessionId: string,
  file: Pick<FilePart, "name" | "digest">,
): readonly OutputPin[] {
  return isPinned(pins, sessionId, file)
    ? pins.filter((pin) => !samePin(pin, sessionId, file))
    : pins
}

export function keptPins(
  pins: readonly OutputPin[],
  removed: (sessionId: string) => boolean,
  listing: (sessionId: string) => PublishedListing | undefined,
): readonly OutputPin[] {
  const kept = pins.filter((pin) => {
    if (removed(pin.sessionId)) return false
    const listed = listing(pin.sessionId)
    if (!listed?.published) return true
    const complete = listed.published.length >= (listed.publishedTotal ?? 0)
    return !complete || listed.published.some((file) => samePin(pin, pin.sessionId, file))
  })
  return kept.length === pins.length ? pins : kept
}

export function parsePins(text: string | null): readonly OutputPin[] {
  if (text === null) return []
  let value: unknown
  try {
    value = JSON.parse(text)
  } catch {
    return []
  }
  if (!Array.isArray(value)) return []
  const pins: OutputPin[] = []
  for (const item of value) {
    if (!isPin(item)) continue
    if (pins.some((pin) => samePin(pin, item.sessionId, item))) continue
    pins.push({
      sessionId: item.sessionId,
      name: item.name,
      digest: item.digest,
      mimeType: item.mimeType,
      size: item.size,
    })
  }
  return pins.slice(-MAX_OUTPUT_PINS)
}

export function serializePins(pins: readonly OutputPin[]): string {
  return JSON.stringify(pins)
}

function isPin(value: unknown): value is OutputPin {
  if (typeof value !== "object" || value === null) return false
  const pin = value as Record<string, unknown>
  return (
    typeof pin.sessionId === "string" &&
    pin.sessionId !== "" &&
    typeof pin.name === "string" &&
    pin.name !== "" &&
    typeof pin.digest === "string" &&
    pin.digest !== "" &&
    typeof pin.mimeType === "string" &&
    typeof pin.size === "number" &&
    Number.isSafeInteger(pin.size) &&
    pin.size >= 0
  )
}

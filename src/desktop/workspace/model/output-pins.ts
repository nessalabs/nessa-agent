import { parseQualifiedId } from "./gateway-id"
import type { FilePart } from "./transcript"

export interface OutputPin {
  readonly sessionId: string
  readonly gatewayId?: string
  readonly artifactId: string
  readonly name: string
  readonly title?: string
  readonly mimeType: string
  readonly size: number
}

export const MAX_OUTPUT_PINS = 24

type PinnedFile = Pick<FilePart, "artifactId">
type ListedFile = Pick<FilePart, "artifactId" | "name" | "title">

export interface PublishedListing {
  readonly published?: readonly ListedFile[]
  readonly publishedTotal?: number
  readonly gatewayId: string
}

export function samePin(pin: OutputPin, sessionId: string, file: PinnedFile): boolean {
  return pin.sessionId === sessionId && pin.artifactId === file.artifactId
}

export function isPinned(
  pins: readonly OutputPin[],
  sessionId: string,
  file: PinnedFile,
): boolean {
  return pins.some((pin) => samePin(pin, sessionId, file))
}

export function pinOutput(
  pins: readonly OutputPin[],
  sessionId: string,
  gatewayId: string,
  file: Pick<FilePart, "artifactId" | "name" | "title" | "mediaType" | "size">,
): readonly OutputPin[] {
  if (isPinned(pins, sessionId, file)) return pins
  const pin: OutputPin = {
    sessionId,
    gatewayId,
    artifactId: file.artifactId,
    name: file.name,
    ...(file.title === undefined ? {} : { title: file.title }),
    mimeType: file.mediaType,
    size: file.size,
  }
  return [...pins, pin].slice(-MAX_OUTPUT_PINS)
}

export function unpinOutput(
  pins: readonly OutputPin[],
  sessionId: string,
  file: PinnedFile,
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
  const kept = pins.flatMap((pin) => {
    if (removed(pin.sessionId)) return []
    const listed = listing(pin.sessionId)
    if (!listed?.published) return [pin]
    const file = listed.published.find((each) => each.artifactId === pin.artifactId)
    if (file) return [calledAs(heldAt(pin, listed.gatewayId), file)]
    if (pinGateway(pin) !== listed.gatewayId) return [pin]
    return listed.published.length < (listed.publishedTotal ?? 0) ? [pin] : []
  })
  return kept.length === pins.length && kept.every((pin, at) => pin === pins[at])
    ? pins
    : kept
}

export function pinGateway({ sessionId, gatewayId }: OutputPin): string {
  return gatewayId ?? parseQualifiedId(sessionId).gatewayId
}

function heldAt(pin: OutputPin, gatewayId: string): OutputPin {
  return pinGateway(pin) === gatewayId ? pin : { ...pin, gatewayId }
}

function calledAs(pin: OutputPin, { name, title }: ListedFile): OutputPin {
  if (pin.name === name && pin.title === title) return pin
  const { title: _, ...rest } = pin
  return { ...rest, name, ...(title === undefined ? {} : { title }) }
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
      ...(item.gatewayId === undefined ? {} : { gatewayId: item.gatewayId }),
      artifactId: item.artifactId,
      name: item.name,
      ...(item.title === undefined ? {} : { title: item.title }),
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
    (pin.gatewayId === undefined ||
      (typeof pin.gatewayId === "string" && pin.gatewayId !== "")) &&
    typeof pin.artifactId === "string" &&
    pin.artifactId !== "" &&
    typeof pin.name === "string" &&
    pin.name !== "" &&
    (pin.title === undefined || typeof pin.title === "string") &&
    typeof pin.mimeType === "string" &&
    typeof pin.size === "number" &&
    Number.isSafeInteger(pin.size) &&
    pin.size >= 0
  )
}

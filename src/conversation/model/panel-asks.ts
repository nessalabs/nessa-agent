export const SETTLE_MS = 500

export interface AskDesk {
  readonly front?: string
  readonly settled: boolean
  readonly details: boolean
  readonly covers?: readonly string[]
}

export type AskEvent =
  | { readonly kind: "settled"; readonly key: string }
  | { readonly kind: "hidden" }
  | { readonly kind: "details" }
  | { readonly kind: "choices"; readonly listed: readonly string[] }

export const emptyDesk: AskDesk = { settled: false, details: false }

export function askKey(ask: {
  readonly reviewId: string
  readonly turnId: string
  readonly permissionId: string
}): string {
  return JSON.stringify([ask.reviewId, ask.turnId, ask.permissionId])
}

export function deskListing(desk: AskDesk, listed: readonly string[]): AskDesk {
  if (desk.front !== undefined && listed.includes(desk.front)) return desk
  const front = listed[0]
  if (front === undefined) return desk.front === undefined ? desk : emptyDesk
  return { ...emptyDesk, front }
}

export function deskAfter(desk: AskDesk, event: AskEvent): AskDesk {
  switch (event.kind) {
    case "settled":
      return desk.front === event.key && !desk.settled ? { ...desk, settled: true } : desk
    case "hidden":
      return desk.settled ? { ...desk, settled: false } : desk
    case "details": {
      const { covers: _closed, ...kept } = desk
      return { ...kept, details: !desk.details }
    }
    case "choices": {
      const { covers, ...closed } = desk
      return covers === undefined && desk.front !== undefined
        ? { ...closed, details: false, covers: event.listed }
        : closed
    }
  }
}

export function answerable(desk: AskDesk): string | undefined {
  return desk.settled ? desk.front : undefined
}

export function coveredByAll(
  desk: AskDesk,
  listed: readonly string[],
): readonly string[] {
  if (!desk.settled || desk.covers === undefined) return []
  return desk.covers.filter((key) => listed.includes(key))
}

export function turnedDownByWords(
  desk: AskDesk,
  listed: readonly string[],
): readonly string[] {
  return desk.settled ? listed : []
}

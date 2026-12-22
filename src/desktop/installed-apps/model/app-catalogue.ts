export type OfferTrust = "nessa" | "team"

export interface AppOffer {
  readonly appId: string
  readonly name: string
  readonly version: string
  readonly digest: string
  readonly trust: OfferTrust
  readonly description?: string
  readonly inNessa: readonly string[]
  readonly onComputer: readonly string[]
  readonly replaces?: string
}

export type CatalogueReading =
  | { readonly kind: "absent" }
  | { readonly kind: "reading" }
  | { readonly kind: "unread"; readonly text: string }
  | { readonly kind: "read"; readonly items: readonly AppOffer[] }

export interface CatalogueReader<Source> {
  readonly source: Source | undefined
  readonly ask: number
  readonly reading: CatalogueReading
}

export type CatalogueEvent<Source> =
  | { readonly type: "asked"; readonly source: Source; readonly ask: number }
  | {
      readonly type: "answered"
      readonly ask: number
      readonly reading: Extract<CatalogueReading, { kind: "read" | "unread" }>
    }

const reading: CatalogueReading = { kind: "reading" }

export const unaskedCatalogue: CatalogueReader<never> = {
  source: undefined,
  ask: 0,
  reading,
}

export function catalogueAfter<Source>(
  reader: CatalogueReader<Source>,
  event: CatalogueEvent<Source>,
): CatalogueReader<Source> {
  if (event.type === "asked")
    return {
      source: event.source,
      ask: event.ask,
      reading: catalogueShown(reader, event.source),
    }
  return event.ask === reader.ask ? { ...reader, reading: event.reading } : reader
}

export function catalogueShown<Source>(
  reader: CatalogueReader<Source>,
  source: Source | undefined,
): CatalogueReading {
  if (source === undefined) return { kind: "absent" }
  return reader.source === source ? reader.reading : reading
}

export function updateFor(
  installed: { readonly appId: string; readonly digest: string },
  offers: readonly AppOffer[],
): AppOffer | undefined {
  return offers.find(
    (offer) => offer.appId === installed.appId && offer.replaces === installed.digest,
  )
}

export type AddAttempt = {
  readonly appId: string
  readonly digest: string
  readonly updates?: true
} & (
  | { readonly kind: "adding" }
  | { readonly kind: "refused" | "notPlaced" | "gone"; readonly words: string }
)

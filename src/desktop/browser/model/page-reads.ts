export type ReadCause = "clock" | "page"

export type PageReads = {
  readonly running: ReadCause | null
  readonly next: ReadCause | null
}

export type PageReadsEvent =
  { readonly kind: "asked"; readonly cause: ReadCause } | { readonly kind: "answered" }

export const noReads: PageReads = { running: null, next: null }

export function stepReads(reads: PageReads, event: PageReadsEvent): PageReads {
  if (event.kind === "answered") return { running: reads.next, next: null }
  if (reads.running === null) return { running: event.cause, next: null }
  const next = reads.next === "clock" ? "clock" : event.cause
  return next === reads.next ? reads : { ...reads, next }
}

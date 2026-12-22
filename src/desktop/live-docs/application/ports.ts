import type { DocEnded, DocJoined, DocPerson, DocSessionStatus } from "../model/doc"

export interface DocSessionListener {
  /** The Yjs state vector of the local text, or undefined before the first `joined`. */
  have(): Uint8Array | undefined
  joined(joined: DocJoined): void
  changed(update: Uint8Array): void
  people(people: readonly DocPerson[]): void
  access(canWrite: boolean): void
  status(status: DocSessionStatus): void
  ended(reason: DocEnded): void
}

export interface DocConnection {
  change(update: Uint8Array): void
  presence(at: Uint8Array | null): void
  leave(): void
}

/** One document as a live editor sees it. Only bytes cross it. */
export interface DocSession {
  open(listener: DocSessionListener): DocConnection
}

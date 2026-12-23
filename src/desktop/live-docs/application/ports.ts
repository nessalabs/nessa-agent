import type {
  DocEnded,
  DocJoined,
  DocPerson,
  DocSessionStatus,
  NotSaved,
} from "../model/doc"

export interface DocSessionListener {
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

export interface DocSession {
  open(listener: DocSessionListener): DocConnection
}

export interface LiveDocKey {
  readonly gatewayId: string
  readonly artifactId: string
}

export interface Lost {
  readonly id: string
  readonly reason: NotSaved
  readonly words: string
}

export interface LiveDocHost {
  notSaved(lost: Lost): Promise<void>
  notLive(): void
}

export interface LiveDocs {
  session(key: LiveDocKey, host: LiveDocHost): DocSession
}

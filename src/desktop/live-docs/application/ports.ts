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

export type SavedVersion =
  { readonly version: number } | { readonly refused: "read_only" | "full" | "away" }

export interface DocConnection {
  change(update: Uint8Array): void
  presence(at: Uint8Array | null): void
  saveVersion(): Promise<SavedVersion>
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

export interface DocName {
  readonly name: string
  readonly title?: string
  readonly mediaType: string
  readonly size: number
  readonly version: number
  readonly digest: string
  readonly recordedAtMs: number
  readonly openedAt: number
  readonly publisher: "person" | "agent"
  readonly conversationId?: string
}

export interface KeptDoc extends LiveDocKey {
  readonly about: DocName
}

export interface LiveDocs {
  keepName(key: LiveDocKey, about: Omit<DocName, "openedAt">): Promise<void>
  kept(): Promise<readonly KeptDoc[]>
  session(key: LiveDocKey, host: LiveDocHost): DocSession
}

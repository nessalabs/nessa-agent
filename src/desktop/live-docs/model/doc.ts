export type DocSessionStatus = "together" | "away"

export type DocEnded = "no_access" | "deleted" | "failed"

export type Refused = "read_only" | "too_large" | "rejected"

export type NotSaved = Refused | DocEnded | "unreachable"

export interface DocJoined {
  readonly writer: number
  readonly canWrite: boolean
  readonly update: Uint8Array
  readonly startOver: boolean
}

export interface DocPerson {
  readonly key: string
  readonly id: string
  readonly name: string
  readonly kind: "person" | "agent"
  readonly at?: Uint8Array
}

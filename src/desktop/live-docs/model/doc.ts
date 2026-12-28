export type DocSessionStatus = "together" | "away"

export type DocEnded = "no_access" | "deleted" | "failed"

export type Refused = "read_only" | "too_large" | "rejected"

export const notSavedReasons = [
  "read_only",
  "too_large",
  "rejected",
  "no_access",
  "deleted",
  "failed",
  "unreachable",
] as const satisfies readonly (Refused | DocEnded | "unreachable")[]

export type NotSaved = (typeof notSavedReasons)[number]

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

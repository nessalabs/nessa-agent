export type DocSessionStatus = "together" | "away"

export type DocEnded = "no_access" | "deleted" | "stopped" | "signed_out" | "failed"

/** Why the gateway will never take a change. */
export type Refused = "read_only" | "too_large" | "rejected"

/** Why something a person typed was not saved. */
export type NotSaved = Refused | "no_access" | "unreachable"

export interface DocJoined {
  /** The Yjs client id to write as, new on each join. */
  readonly writer: number
  readonly canWrite: boolean
  /** What `have()` lacks, or the whole document. */
  readonly update: Uint8Array
  /** True when the local text has to go and `update` is the whole document. */
  readonly startOver: boolean
}

export interface DocPerson {
  /** One open window. */
  readonly key: string
  /** One person, the same in each of their windows. */
  readonly id: string
  readonly name: string
  readonly kind: "person" | "agent"
  /** Where their caret is, passed on as it came. */
  readonly at?: Uint8Array
}

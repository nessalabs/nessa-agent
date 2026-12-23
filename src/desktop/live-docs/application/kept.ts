import type { Copies, Merge } from "@nessalabs/nessa-sync-web"

export interface PersonKeys {
  read(gateway: string): Promise<Uint8Array | undefined>
  keep(gateway: string, key: Uint8Array): Promise<boolean>
  forget(gateway: string): Promise<void>
}

export interface KeptAt {
  readonly scope: string
  readonly stream: string
  readonly key: string
}

export interface KeptChange {
  readonly name?: Uint8Array
  readonly canWrite?: boolean
  readonly numbers?: readonly number[]
}

export interface KeptRecord extends KeptAt {
  readonly name?: Uint8Array
  readonly canWrite: boolean
  readonly numbers: readonly number[]
}

export interface KeptDocsStore {
  all(): Promise<readonly KeptRecord[]>
  add(at: KeptAt, change: KeptChange): Promise<KeptRecord | undefined>
  change(at: KeptAt, change: KeptChange): Promise<KeptRecord | undefined>
  takeNumber(at: KeptAt): Promise<{ canWrite: boolean; number?: number }>
  drop(at: KeptAt): Promise<void>
  forget(scope: string): Promise<void>
  forgetting(): Promise<readonly string[]>
  forgot(scope: string): Promise<void>
}

export interface Keeping {
  readonly keys: PersonKeys
  readonly docs: KeptDocsStore
  readonly copies: Copies
  readonly merge: () => Promise<Merge>
}

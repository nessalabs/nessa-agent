import type { KeepIn, SecretRefusal, StepRow } from "./secret-step"

export interface SavedSecret {
  readonly name: string
  readonly service?: string
  readonly lastFour: string
  readonly keptIn: KeepIn
  readonly inSession?: boolean
}

export interface SavedSecrets {
  readonly items: readonly SavedSecret[]
  readonly vaultLocked: boolean
}

export interface Refused {
  readonly ok: false
  readonly why: SecretRefusal
}
export type Answered<T> = { readonly ok: true; readonly value: T } | Refused

export interface SecretsGateway {
  list(sessionId?: string): Promise<Answered<SavedSecrets>>
  keep(row: StepRow, keepIn: KeepIn, sessionId: string): Promise<Answered<SavedSecrets>>
  lend(name: string, sessionId: string): Promise<Answered<SavedSecrets>>
  replace(name: string, value: string, sessionId: string): Promise<Answered<SavedSecrets>>
  revoke(name: string, sessionId: string): Promise<Answered<SavedSecrets>>
  forget(name: string): Promise<Answered<SavedSecrets>>
}

export function savedSecretDetail({
  service,
  lastFour,
  keptIn,
}: Pick<SavedSecret, "service" | "lastFour" | "keptIn">): string {
  const whose = service ? `${service}, ends in ${lastFour}` : `Ends in ${lastFour}`
  return keptIn === "memory" ? `${whose}. Kept for a day at most.` : whose
}

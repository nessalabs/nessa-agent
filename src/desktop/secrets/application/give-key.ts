import type { Answered, SavedSecrets, SecretsGateway } from "../model/named-secrets"
import type { KeepIn, SecretRefusal } from "../model/secret-step"

export type HowToGive =
  | { readonly how: "keep"; readonly value: string; readonly keepIn: KeepIn }
  | { readonly how: "lend" }
  | { readonly how: "tell" }

export interface GivePorts {
  readonly gateway: Pick<SecretsGateway, "keep" | "lend" | "list">
  readonly sessionId: string
  readonly unlock: () => Promise<boolean>
  readonly tell: () => void
}

export type Ended = SecretRefusal | "closed" | undefined

export async function whenUnlocked(
  unlock: () => Promise<boolean>,
  put: () => Promise<Answered<SavedSecrets>>,
  { unlockFirst = false }: { readonly unlockFirst?: boolean } = {},
): Promise<Ended> {
  const opens = () => unlock().catch(() => false)
  if (unlockFirst && !(await opens())) return "closed"
  const first = await put()
  if (first.ok) return undefined
  if (first.why !== "vault_locked") return first.why
  if (!(await opens())) return "closed"
  const again = await put()
  return again.ok ? undefined : again.why
}

export async function giveKey(
  { gateway, sessionId, unlock, tell }: GivePorts,
  { name, service }: { readonly name: string; readonly service: string | undefined },
  how: HowToGive,
): Promise<Ended> {
  if (how.how === "tell") {
    const now = await gateway.list(sessionId)
    if (!now.ok) return now.why
    const has = now.value.items.some((one) => one.name === name && one.inSession)
    if (has) tell()
    return undefined
  }
  const ended = await whenUnlocked(
    unlock,
    () =>
      how.how === "lend"
        ? gateway.lend(name, sessionId)
        : gateway.keep({ name, service, value: how.value }, how.keepIn, sessionId),
    { unlockFirst: how.how === "keep" && how.keepIn === "vault" },
  )
  if (ended === undefined) tell()
  return ended
}
